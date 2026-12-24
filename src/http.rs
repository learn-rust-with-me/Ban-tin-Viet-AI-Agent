use crate::platform::wide;
use serde_json::Value;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Networking::WinHttp::*;

pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug)]
pub struct Error {
    pub code: u32,
    pub message: String,
}
impl From<String> for Error {
    fn from(message: String) -> Self {
        Self { code: 0, message }
    }
}
impl From<&str> for Error {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        format!("Lỗi hệ thống • {e}").into()
    }
}
pub trait Api {
    fn request(&self, host: &str, path: &str, token: &str, data: Option<Value>) -> Result<Value>;
}

pub struct WinHttp;
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: Each non-null WinHTTP handle has exactly one owner.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
impl Handle {
    fn owned(h: *mut c_void) -> Result<Self> {
        if h.is_null() {
            Err(std::io::Error::last_os_error().into())
        } else {
            Ok(Self(h))
        }
    }
}
fn check(b: i32) -> Result<()> {
    if b == 0 {
        Err(std::io::Error::last_os_error().into())
    } else {
        Ok(())
    }
}

pub fn escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char)
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}
impl Api for WinHttp {
    fn request(&self, host: &str, path: &str, token: &str, data: Option<Value>) -> Result<Value> {
        if !matches!(host, "api.x.com" | "graph.facebook.com" | "api.openai.com")
            || !path.starts_with('/')
            || token.is_empty()
            || !token.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err("Kiểm tra địa chỉ API và khóa truy cập.".into());
        }
        let verb = wide(if data.is_some() { "POST" } else { "GET" });
        let body = data.map(|v| v.to_string()).unwrap_or_default();
        let len = body.len() as u32;
        let headers = wide(&format!(
            "Authorization: Bearer {token}\r\nContent-Type: application/json\r\nAccept: application/json\r\n"
        ));
        let mut status = 0u32;
        let mut bytes = Vec::new();
        // SAFETY: synchronous HTTPS only. Handles outlive all dependent calls and
        // are dropped request-first. No callback retains pointers into Rust.
        unsafe {
            let session = Handle::owned(WinHttpOpen(
                wide("BanTinViet/2.1").as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ))?;
            check(WinHttpSetTimeouts(
                session.0,
                10000,
                15000,
                30000,
                if host == "api.openai.com" {
                    120000
                } else {
                    30000
                },
            ))?;
            let conn = Handle::owned(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
            let req = Handle::owned(WinHttpOpenRequest(
                conn.0,
                verb.as_ptr(),
                wide(path).as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            check(WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                (&raw const policy).cast(),
                4,
            ))?;
            check(WinHttpSendRequest(
                req.0,
                headers.as_ptr(),
                (headers.len() - 1) as u32,
                if len == 0 {
                    null()
                } else {
                    body.as_ptr().cast()
                },
                len,
                len,
                0,
            ))?;
            check(WinHttpReceiveResponse(req.0, null_mut()))?;
            let mut size = 4;
            check(WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &mut size,
                null_mut(),
            ))?;
            if !(200..300).contains(&status) {
                let hint = match status {
                    400 => "Kiểm tra tham số, phiên bản API hoặc quyền.",
                    401 | 403 => "Kiểm tra token, thời hạn và quyền truy cập.",
                    402 | 429 => "Kiểm tra số dư hoặc hạn mức API.",
                    404 => "Không tìm thấy bài hoặc tài khoản.",
                    _ => "Không nhận được xác nhận thành công.",
                };
                return Err(Error {
                    code: status,
                    message: format!("{host} • HTTP {status}. {hint}"),
                });
            }
            let mut buf = [0u8; 16384];
            loop {
                let mut n = 0;
                check(WinHttpReadData(
                    req.0,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut n,
                ))?;
                if n == 0 {
                    break;
                }
                if bytes.len() + n as usize > 12 * 1024 * 1024 {
                    return Err("Phản hồi API quá lớn.".into());
                }
                bytes.extend_from_slice(&buf[..n as usize]);
            }
        }
        let result: Value = serde_json::from_slice(&bytes)
            .map_err(|_| format!("Phản hồi JSON không hợp lệ từ {host}."))?;
        if !result.is_object()
            || result.get("error").is_some()
            || (result.get("errors").is_some() && result.get("data").is_none())
        {
            return Err(format!("{host} không trả về dữ liệu hợp lệ.").into());
        }
        Ok(result)
    }
}
