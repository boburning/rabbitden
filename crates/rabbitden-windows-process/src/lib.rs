//! Owns the Windows process and scratch handles used by emulator sessions.

#![cfg(windows)]

mod app_container;
mod directory;
mod window;
pub use app_container::AppContainer;
pub use directory::{
    STAGE_GUARD_FILE, create_isolated_stage_directory, create_stage_directory,
    hold_recovery_directory, hold_stage_for_cleanup, hold_stage_guard,
};

pub use window::{ProcessWindow, WindowActivation};

use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fs::{File, OpenOptions},
    io,
    marker::PhantomData,
    mem::{size_of, size_of_val},
    os::windows::{
        ffi::OsStrExt as _,
        io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle},
        process::ExitStatusExt as _,
    },
    path::Path,
    process::ExitStatus,
    ptr::{null, null_mut},
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::{
        DUPLICATE_SAME_ACCESS, DuplicateHandle, ERROR_INSUFFICIENT_BUFFER, WAIT_OBJECT_0,
    },
    System::{
        JobObjects::{
            CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject, TerminateJobObject,
        },
        Threading::{
            CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
            EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess, GetExitCodeProcess, INFINITE,
            InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
            PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
            PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
            PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW, UpdateProcThreadAttribute,
            WaitForSingleObject,
        },
    },
};

pub struct SessionProcess {
    job: OwnedHandle,
    process: Arc<OwnedHandle>,
}

impl SessionProcess {
    pub fn spawn(
        executable: &Path,
        directory: &Path,
        command_line: &OsStr,
        variables: &BTreeMap<&str, OsString>,
        stderr: File,
    ) -> io::Result<Self> {
        Self::start(
            executable,
            directory,
            command_line,
            variables,
            SessionAccess::Standard(stderr),
        )
    }

    pub fn spawn_isolated(
        executable: &Path,
        directory: &Path,
        command_line: &OsStr,
        variables: &BTreeMap<&str, OsString>,
        app_container: &AppContainer,
    ) -> io::Result<Self> {
        Self::start(
            executable,
            directory,
            command_line,
            variables,
            SessionAccess::Isolated(app_container),
        )
    }

    #[expect(
        unsafe_code,
        reason = "Win32 starts and assigns this child before it can run"
    )]
    fn start(
        executable: &Path,
        directory: &Path,
        command_line: &OsStr,
        variables: &BTreeMap<&str, OsString>,
        access: SessionAccess<'_>,
    ) -> io::Result<Self> {
        let application = wide_terminated(executable.as_os_str())?;
        let current_directory = wide_terminated(directory.as_os_str())?;
        let mut command_line = wide_terminated(command_line)?;
        let environment = environment_block(variables)?;
        let isolated = matches!(access, SessionAccess::Isolated(_));
        let job = kill_on_close_job(isolated)?;
        let jobs = [job.as_raw_handle()];
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        let (stdio, standard_handles, capabilities);
        // PROCESS_CREATION_CHILD_PROCESS_RESTRICTED (processthreadsapi.h).
        let child_policy = 1u32;
        let mut attributes = Attributes::new(if isolated { 3 } else { 2 })?;
        attributes.insert(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;
        match access {
            SessionAccess::Standard(stderr) => {
                let null_device = OpenOptions::new().read(true).write(true).open("NUL")?;
                stdio = (inheritable_copy(&null_device)?, inheritable_copy(&stderr)?);
                standard_handles = [stdio.0.as_raw_handle(), stdio.1.as_raw_handle()];
                attributes.insert(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &standard_handles)?;
                startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
                startup.StartupInfo.hStdInput = standard_handles[0];
                startup.StartupInfo.hStdOutput = standard_handles[0];
                startup.StartupInfo.hStdError = standard_handles[1];
            }
            SessionAccess::Isolated(app_container) => {
                capabilities = app_container.capabilities();
                attributes.insert(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &capabilities)?;
                attributes.insert(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, &child_policy)?;
            }
        }
        startup.lpAttributeList = attributes.as_mut_ptr();
        let mut child = PROCESS_INFORMATION::default();
        // SAFETY: All strings and the environment have their required NUL terminators.
        // The attribute values, handles and aligned attribute storage outlive
        // CreateProcessW. Only the standard session inherits any handles.
        unsafe {
            check(CreateProcessW(
                application.as_ptr(),
                command_line.as_mut_ptr(),
                null(),
                null(),
                i32::from(!isolated),
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                environment.as_ptr().cast(),
                current_directory.as_ptr(),
                (&raw const startup).cast(),
                &mut child,
            ))?;
            // A successful CreateProcessW transfers these two handles.
            drop(OwnedHandle::from_raw_handle(child.hThread));
            let process = Arc::new(OwnedHandle::from_raw_handle(child.hProcess));
            Ok(Self { job, process })
        }
    }

    /// A window reference keeps the process identity but does not keep its job alive.
    pub fn window(&self) -> ProcessWindow {
        ProcessWindow::new(Arc::clone(&self.process))
    }

    /// A waiter keeps the process handle but does not keep its job alive.
    pub fn waiter(&self) -> ProcessWait {
        ProcessWait(Arc::clone(&self.process))
    }

    #[expect(unsafe_code, reason = "Win32 terminates the private emulator job")]
    pub fn terminate(&self) -> io::Result<()> {
        // SAFETY: This non-inheritable handle owns only the process tree
        // created for this session.
        unsafe { check(TerminateJobObject(self.job.as_raw_handle(), 1)) }
    }
}

enum SessionAccess<'a> {
    Standard(File),
    Isolated(&'a AppContainer),
}

pub struct ProcessWait(Arc<OwnedHandle>);

impl ProcessWait {
    #[expect(unsafe_code, reason = "Win32 waits on a retained process handle")]
    pub fn wait(self) -> io::Result<ExitStatus> {
        // SAFETY: The owned process handle stays open until both calls finish.
        unsafe {
            let process = self.0.as_raw_handle();
            if WaitForSingleObject(process, INFINITE) != WAIT_OBJECT_0 {
                return Err(io::Error::last_os_error());
            }
            let mut code = 0;
            check(GetExitCodeProcess(process, &mut code))?;
            Ok(ExitStatus::from_raw(code))
        }
    }
}

fn wide_terminated(value: &OsStr) -> io::Result<Vec<u16>> {
    let mut units: Vec<_> = value.encode_wide().collect();
    if units.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unexpected NUL in a Windows process path or value",
        ));
    }
    units.push(0);
    Ok(units)
}

fn environment_block(variables: &BTreeMap<&str, OsString>) -> io::Result<Vec<u16>> {
    // Windows expects case-insensitively sorted NAME=value strings and a
    // second NUL. Our caller uses uppercase ASCII keys.
    let mut block = Vec::new();
    for (key, value) in variables {
        if key.is_empty()
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte == b'_')
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Choose an uppercase ASCII process environment key",
            ));
        }
        block.extend(key.encode_utf16().chain([u16::from(b'=')]));
        block.extend(wide_terminated(value)?);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    Ok(block)
}

#[expect(unsafe_code, reason = "Win32 creates a non-inheritable scoped job")]
fn kill_on_close_job(single_process: bool) -> io::Result<OwnedHandle> {
    // SAFETY: Null pointers request an unnamed, non-inheritable job.
    let handle = unsafe { CreateJobObjectW(null(), null()) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: The successful creation supplies a new owned handle.
    let job = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    if single_process {
        limits.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
    }
    // SAFETY: The input has the documented type and size for this information class.
    unsafe {
        check(SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        ))?;
    }
    Ok(job)
}

#[expect(
    unsafe_code,
    reason = "Win32 duplicates explicitly selected standard handles"
)]
fn inheritable_copy(file: &File) -> io::Result<OwnedHandle> {
    let mut copy = null_mut();
    // SAFETY: The source File stays open and DuplicateHandle transfers
    // one inheritable copy in this process when it succeeds.
    unsafe {
        let current = GetCurrentProcess();
        check(DuplicateHandle(
            current,
            file.as_raw_handle(),
            current,
            &mut copy,
            0,
            1,
            DUPLICATE_SAME_ACCESS,
        ))?;
        Ok(OwnedHandle::from_raw_handle(copy))
    }
}

struct Attributes<'values> {
    words: Vec<usize>,
    values: PhantomData<&'values ()>,
}

impl<'values> Attributes<'values> {
    #[expect(
        unsafe_code,
        reason = "Win32 defines and initializes the process attribute buffer"
    )]
    fn new(count: u32) -> io::Result<Self> {
        let mut bytes = 0;
        // SAFETY: A null list probes the number of aligned bytes required.
        unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &mut bytes) };
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_INSUFFICIENT_BUFFER as i32) || bytes == 0 {
            return Err(error);
        }
        let mut words = vec![0; bytes.div_ceil(size_of::<usize>())];
        // SAFETY: The allocation is aligned to an address-sized word and its
        // length is rounded up from the documented byte count.
        unsafe {
            check(InitializeProcThreadAttributeList(
                words.as_mut_ptr().cast(),
                count,
                0,
                &mut bytes,
            ))?
        };
        Ok(Self {
            words,
            values: PhantomData,
        })
    }

    fn as_mut_ptr(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.words.as_mut_ptr().cast()
    }

    #[expect(
        unsafe_code,
        reason = "Win32 attaches borrowed values to the attribute list"
    )]
    fn insert<T>(&mut self, kind: u32, value: &'values T) -> io::Result<()> {
        // SAFETY: The kernel only reads these typed values. The caller keeps them
        // alive until after this attribute list is dropped.
        unsafe {
            check(UpdateProcThreadAttribute(
                self.as_mut_ptr(),
                0,
                kind as usize,
                std::ptr::from_ref(value).cast(),
                size_of_val(value),
                null_mut(),
                null(),
            ))
        }
    }
}

impl Drop for Attributes<'_> {
    #[expect(
        unsafe_code,
        reason = "Win32 releases the initialized process attribute list"
    )]
    fn drop(&mut self) {
        // SAFETY: Only successfully initialized lists reach Drop.
        unsafe { DeleteProcThreadAttributeList(self.as_mut_ptr()) };
    }
}

fn check(result: i32) -> io::Result<()> {
    if result == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
