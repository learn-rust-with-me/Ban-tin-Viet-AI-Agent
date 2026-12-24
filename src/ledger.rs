use crate::{
    Channel,
    http::Result,
    platform::{iso, now},
};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    ptr::null_mut,
};

type Ptr = *mut c_void;
#[link(name = "winsqlite3")]
unsafe extern "C" {
    fn sqlite3_open16(name: *const u16, db: *mut Ptr) -> c_int;
    fn sqlite3_close(db: Ptr) -> c_int;
    fn sqlite3_busy_timeout(db: Ptr, ms: c_int) -> c_int;
    fn sqlite3_prepare_v2(
        db: Ptr,
        sql: *const c_char,
        bytes: c_int,
        out: *mut Ptr,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(
        stmt: Ptr,
        index: c_int,
        value: *const c_char,
        len: c_int,
        destructor: Option<unsafe extern "C" fn(Ptr)>,
    ) -> c_int;
    fn sqlite3_step(stmt: Ptr) -> c_int;
    fn sqlite3_column_text(stmt: Ptr, index: c_int) -> *const u8;
    fn sqlite3_finalize(stmt: Ptr) -> c_int;
    fn sqlite3_changes(db: Ptr) -> c_int;
}

pub struct Ledger(Ptr);
struct Statement(Ptr);
impl Drop for Ledger {
    fn drop(&mut self) {
        unsafe {
            sqlite3_close(self.0);
        }
    }
}
impl Drop for Statement {
    fn drop(&mut self) {
        unsafe {
            sqlite3_finalize(self.0);
        }
    }
}
fn check(rc: c_int) -> Result<()> {
    if rc != 0 {
        Err(format!("Không thể truy cập lịch sử SQLite (mã {rc}).").into())
    } else {
        Ok(())
    }
}
impl Ledger {
    pub fn open(file: &Path) -> Result<Self> {
        use std::os::windows::ffi::OsStrExt;
        let path: Vec<_> = file.as_os_str().encode_wide().chain([0]).collect();
        let mut raw = null_mut();
        // SAFETY: sqlite can return an allocated handle on failure. Own it before checking rc.
        let rc = unsafe { sqlite3_open16(path.as_ptr(), &mut raw) };
        let db = Self(raw);
        check(rc)?;
        unsafe {
            check(sqlite3_busy_timeout(db.0, 2500))?;
        }
        db.run("CREATE TABLE IF NOT EXISTS sent (source TEXT,channel TEXT,state TEXT,remote TEXT,stamp TEXT,PRIMARY KEY(source,channel))",&[])?;
        Ok(db)
    }
    fn run(&self, query: &str, args: &[&str]) -> Result<Option<String>> {
        let sql = CString::new(query).map_err(|_| "SQL không hợp lệ.")?;
        let args = args
            .iter()
            .map(|p| CString::new(*p))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|_| "Giá trị không hợp lệ.")?;
        let mut raw = null_mut();
        // SAFETY: owned inputs stay alive until the statement is finalized. All
        // variable data is bound, never interpolated. Copy output before finalize.
        unsafe {
            check(sqlite3_prepare_v2(
                self.0,
                sql.as_ptr(),
                -1,
                &mut raw,
                null_mut(),
            ))?;
            let stmt = Statement(raw);
            for (i, v) in args.iter().enumerate() {
                check(sqlite3_bind_text(
                    stmt.0,
                    i as i32 + 1,
                    v.as_ptr(),
                    -1,
                    None,
                ))?;
            }
            match sqlite3_step(stmt.0) {
                100 => {
                    let p = sqlite3_column_text(stmt.0, 0);
                    if p.is_null() {
                        return Err("Thiếu trạng thái lịch sử.".into());
                    }
                    Ok(Some(
                        CStr::from_ptr(p.cast()).to_string_lossy().into_owned(),
                    ))
                }
                101 => Ok(None),
                code => Err(format!("Không thể ghi hoặc đọc SQLite (mã {code}).").into()),
            }
        }
    }
    pub fn state(&self, id: &str, ch: Channel) -> Result<Option<String>> {
        self.run("SELECT CASE WHEN state='sent' THEN remote ELSE 'pending' END FROM sent WHERE source=? AND channel=?",&[id,ch.key()])
    }
    pub fn reserve(&self, id: &str, ch: Channel) -> Result<()> {
        self.run(
            "INSERT OR IGNORE INTO sent VALUES (?,?,'pending','',?)",
            &[id, ch.key(), &iso(now())],
        )?;
        self.changed()
    }
    pub fn resolve(&self, id: &str, ch: Channel, remote: Option<&str>) -> Result<()> {
        match remote{
            Some(r)=>self.run("UPDATE sent SET state='sent',remote=? WHERE source=? AND channel=? AND state='pending'",&[r,id,ch.key()])?,
            None=>self.run("DELETE FROM sent WHERE source=? AND channel=? AND state='pending'",&[id,ch.key()])?,
        };
        self.changed()
    }
    fn changed(&self) -> Result<()> {
        if unsafe { sqlite3_changes(self.0) } == 1 {
            Ok(())
        } else {
            Err("Bài đã đăng hoặc trạng thái đã thay đổi. Hãy kiểm tra lịch sử.".into())
        }
    }
}
