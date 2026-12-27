//! Small Win32 helpers shared by the adapter modules.
#![allow(unsafe_code)]

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_INVALID_DATA, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, HWND, LPARAM,
    WIN32_ERROR, WPARAM,
};
use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, PostMessageW};
use windows::core::{HSTRING, Owned, PWSTR};

/// Read a per-user DWORD, distinguishing an absent value from a failed read.
pub fn user_dword(key: &str, name: &str) -> Result<Option<u32>, WIN32_ERROR> {
    let mut value = 0u32;
    let mut bytes = 4u32;
    // SAFETY: `value` is a writable DWORD of `bytes` bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut bytes),
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        ERROR_SUCCESS if bytes == 4 => Ok(Some(value)),
        ERROR_SUCCESS => Err(ERROR_INVALID_DATA),
        error => Err(error),
    }
}

/// Write a per-user DWORD, creating the application key on the first change.
pub fn set_user_dword(key: &str, name: &str, value: u32) -> bool {
    // SAFETY: Windows copies all four bytes of the live DWORD during the call.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_DWORD.0,
            Some((&raw const value).cast()),
            4,
        )
    };
    status == ERROR_SUCCESS
}

/// Milliseconds of unbiased interrupt time. Like the macOS uptime clock, it
/// is monotonic and stops while the system sleeps.
#[must_use]
pub fn clock_ms() -> u64 {
    let mut ticks = 0u64;
    // SAFETY: the pointer refers to a live, writable u64. The call cannot fail
    // with a valid pointer.
    let _ = unsafe { QueryUnbiasedInterruptTime(&raw mut ticks) };
    ticks / 10_000
}

/// A window handle as a plain value, so worker threads can post to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowId(isize);

impl WindowId {
    /// Wrap `hwnd`.
    #[must_use]
    pub fn of(hwnd: HWND) -> Self {
        Self(hwnd.0 as isize)
    }

    /// The window handle.
    #[must_use]
    pub const fn hwnd(self) -> HWND {
        HWND(self.0 as *mut _)
    }

    /// Post `message` to the window. Fails quietly if it no longer exists.
    pub fn post(self, message: u32, wparam: usize) -> bool {
        self.post_with(message, wparam, 0)
    }

    /// Post `message` with both parameters, which must not be pointers.
    pub fn post_with(self, message: u32, wparam: usize, lparam: isize) -> bool {
        // SAFETY: PostMessageW accepts any handle value and reports invalid
        // windows as an error. Neither parameter points into this process.
        unsafe { PostMessageW(Some(self.hwnd()), message, WPARAM(wparam), LPARAM(lparam)) }.is_ok()
    }
}

/// Process that owns `hwnd`, or zero.
#[must_use]
pub fn window_process(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: `pid` is a live, writable u32; invalid windows return zero.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    pid
}

/// The Windows system directory, where curl, tar and `OpenSSH` ship.
#[must_use]
pub fn system_directory() -> PathBuf {
    let mut buffer = [0u16; 260];
    // SAFETY: writes at most `buffer.len()` characters and returns the length.
    let len = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    if len == 0 || len > buffer.len() {
        return PathBuf::from("C:\\Windows\\System32");
    }
    PathBuf::from(OsString::from_wide(&buffer[..len]))
}

/// Attach to the console of the process that started this one, so a
/// command-line mode of this windowed executable can print.
pub fn attach_parent_console() {
    // SAFETY: fails harmlessly when there is no parent console.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// Full path of a process's executable.
#[must_use]
pub fn process_path(pid: u32) -> Option<PathBuf> {
    // SAFETY: opening with query rights has no side effects; the handle is
    // owned and closed on drop.
    let process =
        unsafe { Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?) };
    let mut buffer = vec![0u16; 32_768];
    let mut len = u32::try_from(buffer.len()).ok()?;
    // SAFETY: `buffer` holds `len` u16s and outlives the call, which writes at
    // most `len` characters and stores the written length.
    unsafe {
        QueryFullProcessImageNameW(
            *process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut len,
        )
    }
    .ok()?;
    buffer.truncate(len as usize);
    Some(PathBuf::from(OsString::from_wide(&buffer)))
}
