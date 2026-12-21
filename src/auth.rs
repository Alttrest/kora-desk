use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows_sys::Win32::UI::Shell::ShellExecuteW;

pub fn open_login_url(raw: &str) -> Result<(), String> {
    let parsed = url::Url::parse(raw).map_err(|_| "Geçersiz giriş adresi".to_string())?;
    let allowed = parsed.scheme() == "https"
        || (parsed.scheme() == "http"
            && matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")));
    if !allowed {
        return Err("Giriş adresinin güvenli bir HTTPS adresi olması gerekiyor".into());
    }
    let wide = |s: &str| {
        OsStr::new(s)
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<u16>>()
    };
    let operation = wide("open");
    let url = wide(raw);
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if (result as usize) <= 32 {
        return Err("Giriş sayfası tarayıcıda açılamadı".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejects_untrusted_login_schemes() {
        assert!(super::open_login_url("file:///C:/secret").is_err());
        assert!(super::open_login_url("javascript:alert(1)").is_err());
        assert!(super::open_login_url("http://example.com/login").is_err());
    }
}
