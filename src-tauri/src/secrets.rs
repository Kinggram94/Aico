#[cfg(all(windows, not(test)))]
use base64::{engine::general_purpose::STANDARD, Engine as _};

use crate::error::{AppError, AppResult};

const PREFIX: &str = "enc:v1:";

pub fn is_encrypted(value: &str) -> bool {
    value.starts_with(PREFIX)
}

pub fn encrypt_secret(value: &str) -> AppResult<String> {
    let value = value.trim();
    if value.is_empty() || is_encrypted(value) {
        return Ok(value.to_string());
    }
    #[cfg(all(windows, not(test)))]
    {
        let encrypted = dpapi_protect(value.as_bytes())?;
        Ok(format!("{PREFIX}{}", STANDARD.encode(encrypted)))
    }
    #[cfg(not(all(windows, not(test))))]
    {
        Ok(value.to_string())
    }
}

pub fn decrypt_secret(value: &str) -> AppResult<String> {
    if !is_encrypted(value) {
        return Ok(value.to_string());
    }
    #[cfg(all(windows, not(test)))]
    {
        let raw = STANDARD
            .decode(&value[PREFIX.len()..])
            .map_err(|_| AppError::msg("API Key 密文格式无效，请重新填写"))?;
        let plain = dpapi_unprotect(&raw)?;
        String::from_utf8(plain)
            .map_err(|_| AppError::msg("API Key 解密失败，请重新填写"))
    }
    #[cfg(not(all(windows, not(test))))]
    {
        Ok(value.to_string())
    }
}

#[cfg(windows)]
fn dpapi_protect(data: &[u8]) -> AppResult<Vec<u8>> {
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(AppError::msg("Windows DPAPI 加密失败"));
    }
    let bytes = unsafe {
        std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
    };
    free_blob(output);
    Ok(bytes)
}

#[cfg(windows)]
fn dpapi_unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(AppError::msg(
            "API Key 解密失败，可能已更换 Windows 用户或系统凭据；请重新填写",
        ));
    }
    let bytes = unsafe {
        std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
    };
    free_blob(output);
    Ok(bytes)
}

#[cfg(windows)]
fn free_blob(blob: windows_sys::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB) {
    if !blob.pbData.is_null() {
        unsafe {
            windows_sys::Win32::Foundation::LocalFree(blob.pbData as *mut core::ffi::c_void);
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn dpapi_roundtrip_preserves_secret() {
        let secret = "sk-test-中文-123";
        let encrypted = super::dpapi_protect(secret.as_bytes()).unwrap();
        assert_ne!(encrypted, secret.as_bytes());
        let plain = super::dpapi_unprotect(&encrypted).unwrap();
        assert_eq!(String::from_utf8(plain).unwrap(), secret);
    }
}
