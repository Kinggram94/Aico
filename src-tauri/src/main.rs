#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn configure_dpi() {
    use windows_sys::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    // Set this before Tauri creates any window so logical window sizes and
    // WebView2 CSS pixels stay consistent on high-DPI displays.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

#[cfg(windows)]
mod single_instance {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE,
    };
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, MessageBoxW, SetForegroundWindow, ShowWindow, MB_ICONINFORMATION, MB_OK,
        SW_RESTORE,
    };

    fn wide(value: &str) -> Vec<u16> {
        OsStr::new(value)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub struct Guard(HANDLE);

    impl Drop for Guard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    /// 返回 None 表示已有实例在运行（已尝试聚焦旧窗口）。
    pub fn acquire() -> Option<Guard> {
        unsafe {
            // 开发实例与安装版分开，避免调试时被已安装的 Aico 拦截。
            let mutex_name = if cfg!(debug_assertions) {
                "Local\\com.aico.desktop.SingleInstance.dev"
            } else {
                "Local\\com.aico.desktop.SingleInstance"
            };
            let name = wide(mutex_name);
            let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if handle.is_null() {
                // 创建失败时放行，避免因系统限制导致应用完全打不开。
                return Some(Guard(handle));
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                focus_existing();
                return None;
            }
            Some(Guard(handle))
        }
    }

    fn focus_existing() {
        let title = wide("Aico");
        unsafe {
            let mut hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            for _ in 0..20 {
                if !hwnd.is_null() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
                hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            }
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                return;
            }
            let text = wide("Aico 已在运行。");
            let caption = wide("Aico");
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            );
        }
    }
}

fn main() {
    #[cfg(windows)]
    configure_dpi();
    #[cfg(windows)]
    let _single_instance = match single_instance::acquire() {
        Some(guard) => guard,
        None => return,
    };
    aico_lib::run()
}
