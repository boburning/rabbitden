use std::{
    io,
    os::windows::io::{AsRawHandle as _, OwnedHandle},
    ptr::null_mut,
    sync::Arc,
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{GetProcessId, WaitForSingleObject},
    UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
    },
};

/// A reference to the exact process created for this session.
#[derive(Clone)]
pub struct ProcessWindow(Arc<OwnedHandle>);

pub enum WindowActivation {
    Unavailable,
    Activated,
    Denied,
}

impl ProcessWindow {
    pub(super) fn new(process: Arc<OwnedHandle>) -> Self {
        Self(process)
    }

    pub fn is_open(&self) -> io::Result<bool> {
        let window = self.find_window()?;
        Ok(window.is_some())
    }

    #[expect(unsafe_code, reason = "Win32 activates the verified session window")]
    pub fn activate(&self) -> io::Result<WindowActivation> {
        let Some((window, pid)) = self.find_window()? else {
            return Ok(WindowActivation::Unavailable);
        };
        // Check the process and window again immediately before acting on the HWND.
        if !self.running()? || !window_belongs_to(window, pid) {
            return Ok(WindowActivation::Unavailable);
        }
        // SAFETY: The window came from synchronous enumeration and still belongs
        // to the live process retained by this handle. Win32 checks activation.
        unsafe {
            if IsIconic(window) != 0 {
                ShowWindowAsync(window, SW_RESTORE);
            }
            if GetForegroundWindow() == window || SetForegroundWindow(window) != 0 {
                Ok(WindowActivation::Activated)
            } else {
                Ok(WindowActivation::Denied)
            }
        }
    }

    #[expect(
        unsafe_code,
        reason = "Win32 tests the retained process without waiting"
    )]
    fn running(&self) -> io::Result<bool> {
        // SAFETY: The Arc keeps the process handle open for this zero-duration wait.
        match unsafe { WaitForSingleObject(self.0.as_raw_handle(), 0) } {
            WAIT_TIMEOUT => Ok(true),
            WAIT_OBJECT_0 => Ok(false),
            _ => Err(io::Error::last_os_error()),
        }
    }

    #[expect(
        unsafe_code,
        reason = "Win32 enumerates the top-level windows of the session"
    )]
    fn find_window(&self) -> io::Result<Option<(HWND, u32)>> {
        if !self.running()? {
            return Ok(None);
        }
        // SAFETY: The process handle and the search state outlive the synchronous calls.
        unsafe {
            let pid = GetProcessId(self.0.as_raw_handle());
            if pid == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut search = WindowSearch {
                pid,
                window: null_mut(),
            };
            if EnumWindows(Some(visit_window), (&raw mut search) as LPARAM) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok((!search.window.is_null()).then_some((search.window, pid)))
        }
    }
}

struct WindowSearch {
    pid: u32,
    window: HWND,
}

#[expect(
    unsafe_code,
    reason = "Win32 supplies window handles and the caller's search state"
)]
unsafe extern "system" fn visit_window(window: HWND, state: LPARAM) -> i32 {
    // SAFETY: EnumWindows passes the live WindowSearch pointer verbatim.
    let search = unsafe { &mut *(state as *mut WindowSearch) };
    // SAFETY: Win32 supplied this HWND. Only check visible ownerless windows.
    let main_window =
        unsafe { IsWindowVisible(window) != 0 && GetWindow(window, GW_OWNER).is_null() };
    if search.window.is_null() && main_window && window_belongs_to(window, search.pid) {
        search.window = window;
    }
    1
}

#[expect(
    unsafe_code,
    reason = "Win32 reports the owner of an enumerated window"
)]
fn window_belongs_to(window: HWND, expected_pid: u32) -> bool {
    let mut pid = 0;
    // SAFETY: The output pointer is writable for this call.
    unsafe { GetWindowThreadProcessId(window, &mut pid) != 0 && pid == expected_pid }
}
