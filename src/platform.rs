use std::{
    ptr::null,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    Globalization::{NormalizationC, NormalizeString},
    System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn nfc(s: &str) -> String {
    let src: Vec<u16> = s.encode_utf16().collect();
    if src.is_empty() {
        return String::new();
    }
    // SAFETY: explicit UTF-16 buffer lengths, no NUL termination required.
    unsafe {
        let size = NormalizeString(
            NormalizationC,
            src.as_ptr(),
            src.len() as i32,
            std::ptr::null_mut(),
            0,
        );
        if size <= 0 {
            return s.to_owned();
        }
        let mut dest = vec![0u16; size as usize];
        let n = NormalizeString(
            NormalizationC,
            src.as_ptr(),
            src.len() as i32,
            dest.as_mut_ptr(),
            size,
        );
        if n > 0 {
            String::from_utf16_lossy(&dest[..n as usize])
        } else {
            s.to_owned()
        }
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
const EPOCH: u64 = 11_644_473_600;
fn calendar(seconds: u64, local: bool) -> SYSTEMTIME {
    let ticks = (seconds + EPOCH) * 10_000_000;
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local_time = SYSTEMTIME::default();
    // SAFETY: all input/output structures are fully allocated on the stack.
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc);
        if local && SystemTimeToTzSpecificLocalTime(null(), &utc, &mut local_time) != 0 {
            return local_time;
        }
    }
    utc
}

pub fn iso(t: u64) -> String {
    let d = calendar(t, false);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        d.wYear, d.wMonth, d.wDay, d.wHour, d.wMinute, d.wSecond
    )
}
pub fn local(t: u64) -> String {
    let d = calendar(t, true);
    format!(
        "{:02}/{:02}  {:02}:{:02}",
        d.wDay, d.wMonth, d.wHour, d.wMinute
    )
}

// X supplies UTC timestamps, sometimes with fractional seconds.
pub fn parse_utc(s: &str) -> Option<u64> {
    let raw = s.strip_suffix('Z').or_else(|| s.strip_suffix("+00:00"))?;
    let main = match raw.split_once('.') {
        Some((t, f)) if !f.is_empty() && f.bytes().all(|c| c.is_ascii_digit()) => t,
        Some(_) => return None,
        None => raw,
    };
    if main.len() != 19 || !main.is_ascii() {
        return None;
    }
    let st = SYSTEMTIME {
        wYear: main[..4].parse().ok()?,
        wMonth: main[5..7].parse().ok()?,
        wDay: main[8..10].parse().ok()?,
        wHour: main[11..13].parse().ok()?,
        wMinute: main[14..16].parse().ok()?,
        wSecond: main[17..].parse().ok()?,
        ..Default::default()
    };
    let mut ft = FILETIME::default();
    // SAFETY: both structures are valid for this synchronous call.
    if unsafe { SystemTimeToFileTime(&st, &mut ft) } == 0 {
        return None;
    }
    let secs = (((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64) / 10_000_000;
    let t = secs.checked_sub(EPOCH)?;
    (iso(t).strip_suffix('Z') == Some(main)).then_some(t)
}
