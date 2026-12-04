use std::{
    ffi::{OsStr, c_void},
    fs::File,
    io,
    os::windows::io::AsRawHandle as _,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NOT_FOUND, LocalFree},
        Security::{
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
                EXPLICIT_ACCESS_W, GRANT_ACCESS, GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
                SetEntriesInAclW, SetSecurityInfo, TRUSTEE_IS_SID, TRUSTEE_W,
            },
            CONTAINER_INHERIT_ACE, DACL_SECURITY_INFORMATION, FreeSid, GetSecurityDescriptorSacl,
            LABEL_SECURITY_INFORMATION, OBJECT_INHERIT_ACE, PSID, SECURITY_CAPABILITIES,
        },
        Storage::FileSystem::{
            DELETE, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
        },
    },
    core::w,
};

use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile,
    DeriveAppContainerSidFromAppContainerName, GetAppContainerFolderPath,
};

use windows_sys::Win32::System::Com::CoTaskMemFree;

use crate::{check, wide_terminated};

/// A new package identity with no network or filesystem capabilities.
pub struct AppContainer(PSID);

impl AppContainer {
    #[expect(unsafe_code, reason = "Windows allocates the new AppContainer SID")]
    pub fn create(name: &OsStr) -> io::Result<Self> {
        let name = wide_terminated(name)?;
        let mut sid = null_mut();
        // SAFETY: The strings end in NUL, the capability array is empty, and
        // the function writes a newly owned SID on success.
        let result = unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                w!("RAbbitDen temporary emulator session"),
                w!("Isolated files and process for one RAbbitDen session"),
                null(),
                0,
                &mut sid,
            )
        };
        hresult(result)?;
        Ok(Self(sid))
    }

    /// Read the SID of the profile reserved by a staged session.
    #[expect(
        unsafe_code,
        reason = "Windows returns the SID for a known AppContainer name"
    )]
    pub fn open(name: &OsStr) -> io::Result<Self> {
        let name = wide_terminated(name)?;
        let mut sid = null_mut();
        // SAFETY: The name is NUL-terminated and the out pointer writes a SID.
        hresult(unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &mut sid) })?;
        Ok(Self(sid))
    }

    /// Check whether Windows can resolve the folder for a reserved profile.
    #[expect(
        unsafe_code,
        reason = "Windows resolves the AppContainer SID and folder"
    )]
    pub fn profile_exists(name: &OsStr) -> io::Result<bool> {
        let profile = Self::open(name)?;
        let mut sid_string = null_mut();
        let mut path = null_mut();
        // SAFETY: The owned SID is valid, and the string and path outputs use
        // their documented allocators. Windows only borrows the SID string.
        let result = unsafe {
            check(ConvertSidToStringSidW(profile.0, &mut sid_string))?;
            let _sid_string = LocalBuffer(sid_string.cast());
            let result = GetAppContainerFolderPath(sid_string, &mut path);
            CoTaskMemFree(path.cast());
            result
        };
        match hresult(result) {
            Ok(()) => Ok(true),
            Err(error) if missing(&error) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Remove a profile owned by a recovered or completed session.
    #[expect(
        unsafe_code,
        reason = "Windows removes the named per-user AppContainer"
    )]
    pub fn remove(name: &OsStr) -> io::Result<()> {
        let name = wide_terminated(name)?;
        // SAFETY: The caller supplies its previously reserved profile name.
        // The name storage is NUL-terminated and lives across the call.
        let result = unsafe { DeleteAppContainerProfile(name.as_ptr()) };
        match hresult(result) {
            Err(error) if missing(&error) => Ok(()),
            other => other,
        }
    }

    pub(super) fn capabilities(&self) -> SECURITY_CAPABILITIES {
        SECURITY_CAPABILITIES {
            AppContainerSid: self.0,
            ..Default::default()
        }
    }

    /// Grant access to the new session directory held by this process.
    #[expect(
        unsafe_code,
        reason = "Windows applies ACLs to the retained directory handle"
    )]
    pub fn allow_private_stage(&self, directory: &File) -> io::Result<()> {
        let handle = directory.as_raw_handle();
        let mut descriptor = LocalBuffer(null_mut());
        let mut previous_acl = null_mut();
        let mut new_acl = null_mut();
        let entry = EXPLICIT_ACCESS_W {
            grfAccessPermissions: FILE_GENERIC_READ
                | FILE_GENERIC_WRITE
                | FILE_GENERIC_EXECUTE
                | DELETE,
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: CONTAINER_INHERIT_ACE | OBJECT_INHERIT_ACE,
            Trustee: TRUSTEE_W {
                TrusteeForm: TRUSTEE_IS_SID,
                ptstrName: self.0.cast(),
                ..Default::default()
            },
        };
        // SAFETY: The pinned directory handle and SID remain live. Windows
        // allocates the descriptor and new ACL. The previous ACL is borrowed
        // from the descriptor and remains valid until it is released.
        unsafe {
            os_code(GetSecurityInfo(
                handle,
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &mut previous_acl,
                null_mut(),
                &mut descriptor.0,
            ))?;
            if previous_acl.is_null() {
                return Err(io::Error::other(
                    "The PPSSPP session directory needs a discretionary ACL",
                ));
            }
            os_code(SetEntriesInAclW(1, &entry, previous_acl, &mut new_acl))?;
        }
        let _acl = LocalBuffer(new_acl.cast());
        let mut integrity = LocalBuffer(null_mut());
        let mut label = null_mut();
        let mut present = 0;
        let mut defaulted = 0;
        // SAFETY: The constant describes an inheritable low integrity label.
        // Windows allocates its descriptor and borrows the label from it.
        // Both ACLs remain live until SetSecurityInfo returns.
        unsafe {
            check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
                w!("S:(ML;OICI;NW;;;LW)"),
                SDDL_REVISION_1,
                &mut integrity.0,
                null_mut(),
            ))?;
            check(GetSecurityDescriptorSacl(
                integrity.0,
                &mut present,
                &mut label,
                &mut defaulted,
            ))?;
            if present == 0 || label.is_null() {
                return Err(io::Error::other(
                    "Windows did not return the session integrity label",
                ));
            }
            os_code(SetSecurityInfo(
                handle,
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                new_acl,
                label,
            ))
        }
    }
}

impl Drop for AppContainer {
    #[expect(unsafe_code, reason = "Windows frees the owned AppContainer SID")]
    fn drop(&mut self) {
        // SAFETY: A successful CreateAppContainerProfile transfers exactly this SID.
        unsafe { FreeSid(self.0) };
    }
}

struct LocalBuffer(*mut c_void);

impl Drop for LocalBuffer {
    #[expect(unsafe_code, reason = "Windows releases the temporary ACL storage")]
    fn drop(&mut self) {
        // SAFETY: These APIs use LocalAlloc for successful results. LocalFree accepts NULL.
        unsafe { LocalFree(self.0) };
    }
}

fn missing(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(code)
        if code == ERROR_FILE_NOT_FOUND as i32 || code == ERROR_NOT_FOUND as i32)
}

fn os_code(code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

fn hresult(result: i32) -> io::Result<()> {
    if result >= 0 {
        Ok(())
    } else if result as u32 & 0xffff_0000 == 0x8007_0000 {
        os_code(result as u32 & 0xffff)
    } else {
        Err(io::Error::other(format!(
            "Windows AppContainer error 0x{result:08x}"
        )))
    }
}
