#![allow(dead_code)]

/// التحكم في إشارات Windows للعملية الفرعية
///
/// يستخدم FFI مباشر بدلاً من `windows` crate ليتوافق مع GNU/MinGW target.
/// يعمل فقط على Windows.

// ─── تعريفات FFI ─────────────────────────────────────────────────────────────

#[cfg(target_os = "windows")]
mod ffi {
    pub type HANDLE  = *mut std::ffi::c_void;
    pub type BOOL    = i32;
    pub type DWORD   = u32;

    pub const FALSE:                             BOOL  = 0;
    pub const CTRL_C_EVENT:                      DWORD = 0;
    pub const PROCESS_TERMINATE:                 DWORD = 0x0001;
    pub const PROCESS_SYNCHRONIZE:               DWORD = 0x0010;
    pub const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
    pub const WAIT_OBJECT_0:                     DWORD = 0;
    pub const STILL_ACTIVE:                      DWORD = 259;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn AttachConsole(dwProcessId: DWORD) -> BOOL;
        pub fn FreeConsole() -> BOOL;
        pub fn GenerateConsoleCtrlEvent(
            dwCtrlEvent: DWORD,
            dwProcessGroupId: DWORD,
        ) -> BOOL;
        pub fn OpenProcess(
            dwDesiredAccess: DWORD,
            bInheritHandle: BOOL,
            dwProcessId: DWORD,
        ) -> HANDLE;
        pub fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: DWORD) -> DWORD;
        pub fn TerminateProcess(hProcess: HANDLE, uExitCode: u32) -> BOOL;
        pub fn CloseHandle(hObject: HANDLE) -> BOOL;
        pub fn GetExitCodeProcess(hProcess: HANDLE, lpExitCode: *mut DWORD) -> BOOL;
    }
}

// ─── API العام ────────────────────────────────────────────────────────────────

/// ينفذ إغلاق آمن للعملية:
/// 1. إرسال CTRL_C_EVENT  
/// 2. انتظار timeout_secs  
/// 3. إنهاء قسري إذا لم تنتهِ
pub fn graceful_stop(pid: u32, timeout_secs: u64) -> anyhow::Result<()> {
    #[cfg(target_os = "windows")]
    {
        return windows_graceful_stop(pid, timeout_secs);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let pid_str = pid.to_string();
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &pid_str])
            .status();
        std::thread::sleep(std::time::Duration::from_secs(timeout_secs.min(10)));
        let _ = std::process::Command::new("kill")
            .args(["-KILL", &pid_str])
            .status();
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn windows_graceful_stop(pid: u32, timeout_secs: u64) -> anyhow::Result<()> {
    use ffi::*;

    unsafe {
        // ─── 1. فصل الـ console الحالي ────────────────────────────────────
        let _ = FreeConsole();

        if AttachConsole(pid) == FALSE {
            tracing::warn!("AttachConsole({}) failed — direct terminate", pid);
            return force_terminate(pid, 5);
        }

        // ─── 2. إرسال CTRL+C ──────────────────────────────────────────────
        let ctrl_ok = GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0);

        // ─── 3. فك الإرفاق فوراً ──────────────────────────────────────────
        let _ = FreeConsole();

        if ctrl_ok == FALSE {
            tracing::warn!("GenerateConsoleCtrlEvent failed — direct terminate");
            return force_terminate(pid, 5);
        }

        // ─── 4. فتح handle للانتظار ───────────────────────────────────────
        let handle = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, FALSE, pid);
        if handle.is_null() {
            return Ok(());
        }

        // ─── 5. انتظار الإغلاق الطوعي ────────────────────────────────────
        let timeout_ms = (timeout_secs * 1000).min(u32::MAX as u64) as u32;
        let wait = WaitForSingleObject(handle, timeout_ms);

        if wait == WAIT_OBJECT_0 {
            let _ = CloseHandle(handle);
            tracing::info!("Process {} exited gracefully", pid);
            return Ok(());
        }

        // ─── 6. إنهاء قسري (fallback) ────────────────────────────────────
        tracing::warn!("Process {} did not exit in {}s — forcing", pid, timeout_secs);
        let _ = TerminateProcess(handle, 1);
        let _ = CloseHandle(handle);
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn force_terminate(pid: u32, wait_secs: u64) -> anyhow::Result<()> {
    use ffi::*;
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, FALSE, pid);
        if !handle.is_null() {
            std::thread::sleep(std::time::Duration::from_secs(wait_secs));
            let _ = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
        }
    }
    Ok(())
}

/// يتحقق إذا كانت العملية لا تزال تعمل
pub fn is_process_running(pid: u32) -> bool {
    #[cfg(target_os = "windows")]
    {
        use ffi::*;
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
            if handle.is_null() { return false; }
            let mut code: DWORD = 0;
            let _ = GetExitCodeProcess(handle, &mut code);
            let _ = CloseHandle(handle);
            code == STILL_ACTIVE
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::path::Path::new(&format!("/proc/{}", pid)).exists()
    }
}
