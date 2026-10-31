//! Windows 剪贴板读取：绕过 WebView2 的异步剪贴板权限限制，
//! 供全局右键菜单「粘贴」使用（复制走前端 navigator.clipboard 即可）。

use crate::error::{AppError, AppResult};

#[tauri::command]
pub fn read_clipboard_text() -> AppResult<String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, OpenClipboard,
        };
        use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
        use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err(AppError::msg("剪贴板被其他程序占用"));
            }
            let handle = GetClipboardData(CF_UNICODETEXT as u32);
            if handle.is_null() {
                CloseClipboard();
                return Ok(String::new());
            }
            let ptr = GlobalLock(handle) as *const u16;
            if ptr.is_null() {
                CloseClipboard();
                return Err(AppError::msg("剪贴板内容读取失败"));
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 {
                len += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
            GlobalUnlock(handle);
            CloseClipboard();
            Ok(text)
        }
    }
    #[cfg(not(windows))]
    {
        Err(AppError::msg("当前平台不支持"))
    }
}
