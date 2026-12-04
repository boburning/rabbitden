use std::{
    ffi::OsStr,
    fs::File,
    io,
    mem::size_of,
    os::windows::{
        fs::MetadataExt as _,
        io::{AsRawHandle as _, FromRawHandle as _},
    },
    ptr::{null, null_mut},
};
use windows_sys::{
    Wdk::{
        Foundation::OBJECT_ATTRIBUTES,
        Storage::FileSystem::{
            FILE_CREATE, FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE, FILE_OPEN,
            FILE_SYNCHRONOUS_IO_NONALERT, NTCREATEFILE_CREATE_DISPOSITION,
            NTCREATEFILE_CREATE_OPTIONS, NtCreateFile,
        },
    },
    Win32::{
        Foundation::{
            OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE, RtlNtStatusToDosError, UNICODE_STRING,
        },
        Storage::FileSystem::{
            DELETE, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT, FILE_LIST_DIRECTORY,
            FILE_READ_ATTRIBUTES, FILE_READ_DATA, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TRAVERSE,
            SYNCHRONIZE,
        },
        System::IO::IO_STATUS_BLOCK,
    },
};

const DIRECTORY_READ: u32 = FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES;
pub const STAGE_GUARD_FILE: &str = ".raden-stage";

/// Reserve a new directory and return the handle from that same operation.
pub fn create_stage_directory(parent: &File, name: &OsStr) -> io::Result<(File, File)> {
    let stage = open_relative(
        parent,
        name,
        FILE_CREATE,
        FILE_DIRECTORY_FILE,
        DIRECTORY_READ,
    )?;
    // Create a file relative to the directory object before any named-path
    // writes. The directory then stays nonempty during staging and play.
    let guard = open_relative(
        &stage,
        OsStr::new(STAGE_GUARD_FILE),
        FILE_CREATE,
        FILE_NON_DIRECTORY_FILE,
        FILE_READ_DATA | FILE_READ_ATTRIBUTES,
    )?;
    Ok((stage, guard))
}

pub fn hold_stage_guard(stage: &File) -> io::Result<File> {
    open_relative(
        stage,
        OsStr::new(STAGE_GUARD_FILE),
        FILE_OPEN,
        FILE_NON_DIRECTORY_FILE,
        FILE_READ_DATA | FILE_READ_ATTRIBUTES,
    )
}

/// Refuse an active stage whose owner denies delete sharing.
pub fn hold_stage_for_cleanup(parent: &File, name: &OsStr) -> io::Result<File> {
    open_relative(
        parent,
        name,
        FILE_OPEN,
        FILE_DIRECTORY_FILE,
        DIRECTORY_READ | DELETE,
    )
}

#[expect(
    unsafe_code,
    reason = "NtCreateFile binds the new directory and its handle in one operation"
)]
fn open_relative(
    parent: &File,
    name: &OsStr,
    disposition: NTCREATEFILE_CREATE_DISPOSITION,
    options: NTCREATEFILE_CREATE_OPTIONS,
    access: u32,
) -> io::Result<File> {
    let name = name
        .to_str()
        .filter(|name| {
            !name.is_empty()
                && name.len() <= 64
                && !matches!(*name, "." | "..")
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte))
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid Windows session path component",
            )
        })?;
    let mut wide: Vec<_> = name.encode_utf16().collect();
    let bytes = (wide.len() * size_of::<u16>()) as u16;
    let name = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: wide.as_mut_ptr(),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &raw const name,
        Attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
        SecurityDescriptor: null(),
        SecurityQualityOfService: null(),
    };
    let mut information = IO_STATUS_BLOCK::default();
    let mut handle = null_mut();
    // SAFETY: The parent and name storage stay live across synchronous I/O.
    // The validated nonempty name is one component relative to this handle.
    // The call writes a fresh handle and the exact IO_STATUS_BLOCK type.
    let status = unsafe {
        NtCreateFile(
            &mut handle,
            access | SYNCHRONIZE,
            &raw const attributes,
            &mut information,
            null(),
            FILE_ATTRIBUTE_NORMAL,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            disposition,
            options | FILE_SYNCHRONOUS_IO_NONALERT,
            null(),
            0,
        )
    };
    if status < 0 {
        // SAFETY: The converter accepts an NTSTATUS value from the call.
        return Err(io::Error::from_raw_os_error(
            unsafe { RtlNtStatusToDosError(status) } as i32,
        ));
    }
    if handle.is_null() {
        return Err(io::Error::other("Windows did not return a session handle"));
    }
    // SAFETY: Successful NtCreateFile transfers ownership of this handle.
    let file = unsafe { File::from_raw_handle(handle) };
    let metadata = file.metadata()?;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || metadata.is_dir() != (options == FILE_DIRECTORY_FILE)
    {
        return Err(io::Error::other(
            "Windows session paths must refer to ordinary files and directories",
        ));
    }
    Ok(file)
}
