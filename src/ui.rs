//! Win32 owns the widgets. Commands are processed after dispatch so nested
//! painting never sees a mutable reference to the application state.
mod paint;
use crate::{
    Channel,
    agent::{self, Config, Story, TOPICS},
    http::{Result, WinHttp},
    platform::{local, now, wide},
    x_text,
};
use std::{
    cell::RefCell,
    process::Command,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver},
    thread,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
    UI::{
        Controls::*, HiDpi::*, Input::KeyboardAndMouse::EnableWindow, Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
};
const SCAN: i32 = 101;
const CSV: i32 = 114;
const DEMO: i32 = 102;
const SETTINGS: i32 = 103;
const LIST: i32 = 104;
const LINK: i32 = 105;
const SOURCE: i32 = 106;
const RIGHTS: i32 = 107;
const TRANSLATE: i32 = 108;
const FACEBOOK: i32 = 109;
const SHORT: i32 = 110;
const BODY: i32 = 111;
const COPY: i32 = 112;
const SEND: i32 = 113;
const FILTER: i32 = 120;
const EVENT: u32 = WM_APP + 1;
const RESIZE: u32 = WM_APP + 2;

thread_local! {
    static VIEW:RefCell<paint::View>=RefCell::new(paint::View::default());
}
fn pick_csv(w: HWND) -> Result<Option<std::path::PathBuf>> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut path = vec![0u16; 32768];
    let filter = wide("X Feed Digest (*.csv, *.tsv)\0*.csv;*.tsv\0");
    let title = wide("Chọn danh sách tài khoản hoặc bài viết của X Feed Digest");
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: w,
        lpstrTitle: title.as_ptr(),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        lpstrFilter: filter.as_ptr(),
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    // SAFETY: the dialog is synchronous and all UTF-16 buffers outlive the call.
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        if unsafe { CommDlgExtendedError() } == 0 {
            return Ok(None);
        }
        return Err("Không thể mở hộp thoại chọn CSV.".into());
    }
    let len = path
        .iter()
        .position(|v| *v == 0)
        .ok_or("Đường dẫn CSV quá dài.")?;
    Ok(Some(OsString::from_wide(&path[..len]).into()))
}
fn scale(v: i32) -> i32 {
    VIEW.with_borrow(|s| v * s.dpi / 96)
}
fn rect(w: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(w, &mut r);
    }
    r
}
fn item(w: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(w, id) }
}
fn send(w: HWND, id: i32, msg: u32, a: usize, b: isize) -> isize {
    unsafe { SendMessageW(item(w, id), msg, a, b) }
}
fn text(w: HWND, s: &str) {
    unsafe {
        SetWindowTextW(
            w,
            wide(&s.replace("\r\n", "\n").replace('\n', "\r\n")).as_ptr(),
        );
    }
}
fn read(w: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(w);
        let mut buf = vec![0; n as usize + 1];
        let len = GetWindowTextW(w, buf.as_mut_ptr(), n + 1);
        String::from_utf16_lossy(&buf[..len as usize]).replace("\r\n", "\n")
    }
}
fn enable(w: HWND, id: i32, yes: bool) {
    unsafe {
        EnableWindow(item(w, id), yes as i32);
    }
}
fn refresh(w: HWND) {
    unsafe {
        InvalidateRect(w, null(), 0);
    }
}
fn msg(w: HWND, message: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            w,
            wide(message).as_ptr(),
            wide("Bản tin Việt").as_ptr(),
            flags,
        )
    }
}
pub fn report(message: &str) {
    msg(null_mut(), message, MB_OK | MB_ICONINFORMATION);
}

fn copy(w: HWND, s: &str) -> bool {
    let data = wide(&s.replace("\r\n", "\n").replace('\n', "\r\n"));
    // SAFETY: ownership of GMEM_MOVEABLE passes to Windows only on success.
    unsafe {
        if OpenClipboard(w) == 0 {
            return false;
        }
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        let mut ok = false;
        if !mem.is_null() {
            let addr = GlobalLock(mem).cast::<u16>();
            if !addr.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), addr, data.len());
                GlobalUnlock(mem);
                ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
            }
            if !ok {
                GlobalFree(mem);
            }
        }
        CloseClipboard();
        ok
    }
}

fn layout(w: HWND) {
    let r = rect(w);
    let dpi = VIEW.with_borrow(|s| s.dpi);
    let width = r.right * 96 / dpi;
    let h = r.bottom * 96 / dpi;
    let left = width * 41 / 100;
    let x = left + 40;
    let end = width - 44;
    let span = end - x;
    let source_h = (h / 6).clamp(85, 180);
    let line = 193 + source_h;
    let place = |id, a, b, c, d| unsafe {
        SetWindowPos(
            item(w, id),
            null_mut(),
            scale(a),
            scale(b),
            scale(c),
            scale(d),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    };
    place(SETTINGS, width - 166, 14, 138, 34);
    place(DEMO, width - 296, 14, 119, 34);
    place(SCAN, width - 198, 82, 170, 40);
    place(CSV, width - 358, 82, 148, 40);
    let mut at = 26;
    let gap = 6;
    let unit = (left - 26 - 3 * gap) / 10;
    for (i, n) in [2, 4, 2, 2].into_iter().enumerate() {
        place(FILTER + i as i32, at, 146, n * unit, 33);
        at += n * unit + gap;
    }
    place(LIST, 26, 191, left - 26, h - 242);
    place(LINK, end - 106, 149, 106, 30);
    place(SOURCE, x, 190, span, source_h);
    place(RIGHTS, x, line + 8, span - 145, 28);
    place(TRANSLATE, end - 140, line + 5, 140, 34);
    place(FACEBOOK, x, line + 54, 134, 34);
    place(SHORT, x + 142, line + 54, 133, 34);
    place(BODY, x, line + 100, span, h - 258 - line);
    place(COPY, x, h - 94, 177, 36);
    place(SEND, end - 186, h - 94, 186, 36);
    refresh(w);
}
fn controls(w: HWND) -> Result<()> {
    let child = |id: i32, kind: &str, label: &str, style: u32| -> Result<()> {
        // SAFETY: the parent stays valid throughout control creation. Class and
        // title are copied by CreateWindowExW. The child identifier is not a pointer.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                wide(kind).as_ptr(),
                wide(label).as_ptr(),
                WS_TABSTOP | WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                1,
                1,
                w,
                id as HMENU,
                GetModuleHandleW(null()),
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let font = VIEW.with_borrow(|s| s.fonts[if id == RIGHTS { 0 } else { 1 }]);
        send(w, id, WM_SETFONT, font as usize, 0);
        Ok(())
    };
    let button = |id, label| child(id, "BUTTON", label, BS_OWNERDRAW as u32);
    button(SETTINGS, "Kết nối API")?;
    button(DEMO, "Bản mẫu")?;
    button(SCAN, "Quét bài trên X")?;
    button(CSV, "Quét từ CSV")?;
    for (i, label) in ["Tất cả", "AI & công nghệ", "Quốc tế", "Kinh tế"]
        .iter()
        .enumerate()
    {
        button(FILTER + i as i32, label)?;
    }
    child(
        LIST,
        "LISTBOX",
        "",
        (LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32
            | WS_VSCROLL,
    )?;
    send(w, LIST, LB_SETITEMHEIGHT, 0, scale(108) as isize);
    button(LINK, "Mở nguồn")?;
    let edit = (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32 | WS_VSCROLL;
    child(SOURCE, "EDIT", "", edit | ES_READONLY as u32)?;
    child(
        RIGHTS,
        "BUTTON",
        "Tôi có quyền dịch và đăng lại.",
        BS_AUTOCHECKBOX as u32,
    )?;
    button(TRANSLATE, "Dịch tiếng Việt")?;
    button(FACEBOOK, "Fanpage")?;
    button(SHORT, "X  ·  Rút gọn")?;
    child(BODY, "EDIT", "", edit)?;
    for id in [BODY, SOURCE] {
        send(w, id, EM_SETLIMITTEXT, 130000, 0);
        send(w, id, EM_SETMARGINS, 3, (scale(8) * 65537) as isize);
    }
    button(COPY, "Sao chép cả nguồn")?;
    button(SEND, "Đăng lên Fanpage")?;
    layout(w);
    Ok(())
}

unsafe extern "system" fn window(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    // SAFETY: Win32 supplies the documented message-specific pointers. This
    // procedure never keeps them after returning and never borrows Desk.
    unsafe {
        match m {
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            WM_CLOSE => {
                PostMessageW(w, EVENT, 0, 0);
                0
            }
            WM_GETMINMAXINFO => {
                let info = &mut *(b as *mut MINMAXINFO);
                info.ptMinTrackSize = POINT {
                    x: scale(934),
                    y: scale(682),
                };
                0
            }
            WM_SIZE => {
                if a != SIZE_MINIMIZED as usize {
                    PostMessageW(w, RESIZE, 0, 0);
                }
                0
            }
            WM_COMMAND => {
                let id = a & 65535;
                let code = (a >> 16) as u32;
                if (id == BODY as usize && code == EN_CHANGE)
                    || (id == LIST as usize && code == LBN_SELCHANGE)
                    || (id != BODY as usize
                        && id != SOURCE as usize
                        && id != LIST as usize
                        && code == 0)
                {
                    PostMessageW(w, EVENT, id, 0);
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                paint::background(w);
                0
            }
            WM_DRAWITEM => {
                paint::control(&*(b as *const DRAWITEMSTRUCT));
                1
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
                let dc = a as HDC;
                SetTextColor(dc, paint::INK);
                SetBkColor(dc, paint::WHITE);
                GetStockObject(WHITE_BRUSH) as isize
            }
            _ => DefWindowProcW(w, m, a, b),
        }
    }
}

enum Update {
    Found(Vec<Story>, String, u64, bool),
    Drafts([String; 2]),
    Sent(String),
}
struct Desk {
    w: HWND,
    c: Config,
    stories: Vec<Story>,
    visible: Vec<usize>,
    index: Option<usize>,
    filter: i32,
    sample: bool,
    csv: bool,
    stamp: u64,
    ch: Channel,
    task: Option<Receiver<Result<Update>>>,
    review: Option<String>,
}
impl Desk {
    fn new(w: HWND, c: Config) -> Self {
        let stamp = now();
        Self {
            w,
            c,
            stories: agent::demo(stamp),
            visible: Vec::new(),
            index: None,
            filter: FILTER,
            sample: true,
            csv: false,
            stamp,
            ch: Channel::Fb,
            task: None,
            review: None,
        }
    }
    fn status(&self, s: impl Into<String>) {
        VIEW.with_borrow_mut(|v| v.status = s.into());
        refresh(self.w);
    }
    fn list(&mut self) {
        self.visible = self
            .stories
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                self.filter == FILTER || s.post.topic as i32 == self.filter - FILTER - 1
            })
            .map(|(i, _)| i)
            .collect();
        VIEW.with_borrow_mut(|v| {
            v.filter = self.filter;
            v.rows = self
                .visible
                .iter()
                .map(|&i| self.stories[i].post.clone())
                .collect();
            v.badge = if self.sample {
                "DỮ LIỆU MẪU"
            } else if self.csv {
                "DỮ LIỆU X  ·  CSV"
            } else {
                "DỮ LIỆU X"
            }
            .into();
            v.subtitle = format!(
                "{} bài {}    /    {}    /    Cập nhật {}",
                self.stories.len(),
                if self.sample {
                    "minh họa"
                } else {
                    "được chọn"
                },
                if self.csv {
                    "Nguồn từ CSV"
                } else {
                    "3 chủ đề"
                },
                local(self.stamp)
            );
        });
        send(self.w, LIST, LB_RESETCONTENT, 0, 0);
        for &i in &self.visible {
            let s = &self.stories[i].post;
            let title = format!(
                "{} • {} • {}",
                TOPICS[s.topic],
                s.author,
                s.body.chars().take(100).collect::<String>()
            );
            send(
                self.w,
                LIST,
                LB_ADDSTRING,
                0,
                wide(&title).as_ptr() as isize,
            );
        }
        send(self.w, LIST, LB_SETCURSEL, 0, 0);
        for id in FILTER..FILTER + 4 {
            refresh(item(self.w, id))
        }
        unsafe {
            ShowWindow(
                item(self.w, LIST),
                if self.visible.is_empty() {
                    SW_HIDE
                } else {
                    SW_SHOW
                },
            );
        }
        self.select();
    }
    fn select(&mut self) {
        self.index = self
            .visible
            .get(send(self.w, LIST, LB_GETCURSEL, 0, 0) as usize)
            .copied();
        let s = self.index.map(|i| &self.stories[i]);
        VIEW.with_borrow_mut(|v| {
            v.author = s
                .map(|s| {
                    format!(
                        "{}   @{}   ·   {}",
                        s.post.author,
                        s.post.handle,
                        local(s.post.created)
                    )
                })
                .unwrap_or_default();
            v.credit = s.map(|s| s.post.credit()).unwrap_or_default();
        });
        text(item(self.w, SOURCE), s.map_or("", |s| &s.post.body));
        send(
            self.w,
            RIGHTS,
            BM_SETCHECK,
            s.is_some_and(|s| s.rights) as usize,
            0,
        );
        self.edit();
    }
    fn edit(&self) {
        VIEW.with_borrow_mut(|v| v.short = self.ch == Channel::X);
        for id in [FACEBOOK, SHORT] {
            refresh(item(self.w, id))
        }
        text(
            item(self.w, BODY),
            self.index
                .map_or("", |i| self.stories[i].drafts[self.ch as usize].as_str()),
        );
        self.update();
    }
    fn update(&self) {
        let w = self.w;
        let s = self.index.map(|i| &self.stories[i]);
        let body = s.map_or("", |s| s.drafts[self.ch as usize].as_str());
        let full = s.map_or_else(String::new, |s| s.post.compose(body));
        let count = if self.ch == Channel::X {
            x_text::weight(&full)
        } else {
            full.chars().count()
        };
        let over = if self.ch == Channel::X {
            count > x_text::limit()
        } else {
            body.chars().count() > 60000
        };
        let locked = self.review.is_some();
        let ready = self.task.is_none();
        let free = ready && !locked;
        let live = free && !self.sample && s.is_some();
        let rights = s.is_some_and(|s| s.rights);
        let state = s.and_then(|s| s.states[self.ch as usize].as_deref());
        let valid = !body.trim().is_empty() && !over;
        let caption = if locked {
            "Xác nhận đăng".into()
        } else if state == Some("pending") {
            "Chờ đối chiếu".into()
        } else if state.is_some() {
            "Đã đăng".into()
        } else {
            format!("Đăng lên {}", self.ch.label())
        };
        for (id, label) in [
            (SEND, caption.as_str()),
            (
                COPY,
                if locked {
                    "Quay lại sửa"
                } else {
                    "Sao chép cả nguồn"
                },
            ),
        ] {
            if read(item(w, id)) != label {
                text(item(w, id), label);
                refresh(item(w, id));
            }
        }
        for id in [
            SETTINGS,
            DEMO,
            SCAN,
            CSV,
            LIST,
            FILTER,
            FILTER + 1,
            FILTER + 2,
            FILTER + 3,
            FACEBOOK,
            SHORT,
        ] {
            enable(w, id, free)
        }
        enable(w, LINK, !self.sample && s.is_some() && ready);
        enable(w, RIGHTS, live);
        enable(w, TRANSLATE, live && rights && self.c.translate());
        enable(w, COPY, ready && !body.trim().is_empty());
        enable(
            w,
            SEND,
            ready && !self.sample && valid && rights && self.c.ready(self.ch) && state.is_none(),
        );
        send(w, BODY, EM_SETREADONLY, (!free || s.is_none()) as usize, 0);
        VIEW.with_borrow_mut(|v|{
            v.long=over;
            v.count=if self.ch==Channel::X{format!("≈ {count} / {}",x_text::limit())}else{format!("{count} ký tự")};
            if ready{
                v.status=if locked{format!("Sắp đăng công khai lên {}. Kiểm tra lại nội dung và nguồn trước khi xác nhận.",self.c.target(self.ch))}
                else if self.sample{"Bài và liên kết minh họa. Chế độ mẫu không thể đăng công khai.".into()}
                else if s.is_none(){"Không có bài phù hợp với bộ lọc.".into()}
                else if let Some(id)=state{
                    if id=="pending"{"Chưa rõ kết quả. Kiểm tra tài khoản trước khi đối chiếu lịch sử.".into()}
                    else{format!("Đã đăng lên {} · ID {id}",self.ch.label())}
                }else if over{"Bản dịch quá dài. Hãy rút gọn nội dung trước khi đăng.".into()}
                else if !rights{"Kiểm tra quyền dịch, sử dụng và đăng lại bài gốc.".into()}
                else if !self.c.translate(){"Thiếu OPENAI_API_KEY. Bạn có thể nhập bản dịch thủ công.".into()}
                else if !self.c.ready(self.ch){format!("Chưa cấu hình kênh {}. Bạn có thể sao chép bản dịch.",self.ch.label())}
                else{"Bản nháp chỉ lưu trong phiên. Kiểm tra số liệu và ngữ cảnh trước khi đăng.".into()};
            }
        });
        refresh(w);
    }
    fn work(&mut self, label: &str, job: impl FnOnce(Config) -> Result<Update> + Send + 'static) {
        let c = self.c.clone();
        let (tx, rx) = mpsc::channel();
        self.task = Some(rx);
        self.update();
        self.status(label);
        thread::spawn(move || {
            let _ = tx.send(job(c));
        });
    }
    fn poll(&mut self) {
        let Some(rx) = &self.task else { return };
        let answer = match rx.try_recv() {
            Ok(res) => res,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("Luồng xử lý đã dừng. Hãy kiểm tra lịch sử.".into()),
        };
        self.task = None;
        let mut message = String::new();
        match answer {
            Ok(Update::Found(rows, warn, t, csv)) => {
                self.sample = false;
                self.csv = csv;
                self.stories = rows;
                self.stamp = t;
                self.filter = FILTER;
                self.list();
                message = warn;
            }
            Ok(Update::Drafts(drafts)) => {
                if let Some(i) = self.index {
                    self.stories[i].drafts = drafts;
                    self.edit()
                }
            }
            Ok(Update::Sent(id)) => {
                message = format!("Đã đăng lên {}.\nID {id}", self.c.target(self.ch))
            }
            Err(e) => message = e.message,
        }
        if let Some(i) = self.index
            && !self.sample
        {
            let s = &mut self.stories[i];
            if let Err(e) = self.c.db().and_then(|db| s.state(&db)) {
                s.states = [Some("pending".into()), Some("pending".into())];
                message = e.message;
            }
        }
        self.update();
        if !message.is_empty() {
            msg(self.w, &message, MB_OK | MB_ICONINFORMATION);
        }
    }
    fn setup(&self) -> Result<()> {
        if self.c.demo {
            return Err(
                "Bạn đang chạy với --demo. Mở lại ứng dụng bình thường để dùng API.".into(),
            );
        }
        let status = |v| {
            if v {
                "Đã cấu hình"
            } else {
                "Chưa cấu hình"
            }
        };
        let message = format!(
            "Tìm bài trên X     {}\nDịch với OpenAI     {}\nĐăng lên X     {}\nĐăng Fanpage     {}\n\nMỗi lần quét lấy tối đa {} kết quả, chọn tối đa {} bài mỗi nhóm. X và OpenAI có thể tính phí. Trạng thái chỉ cho biết đã nhập khóa.\n\nMở config.local.json bằng Notepad? Lưu và mở lại ứng dụng để áp dụng. Không chia sẻ tệp này.",
            status(self.c.search()),
            status(self.c.translate()),
            status(self.c.ready(Channel::X)),
            status(self.c.ready(Channel::Fb)),
            self.c.cap(),
            self.c.top
        );
        if msg(self.w, &message, MB_YESNO | MB_ICONINFORMATION) == IDYES {
            let path = self.c.home.join("config.local.json");
            if !path.try_exists()? {
                use std::io::Write;
                std::fs::File::create_new(&path)?.write_all(agent::TEMPLATE.as_bytes())?;
            }
            Command::new("notepad.exe").arg(path).spawn()?;
        }
        Ok(())
    }
    fn event(&mut self, id: i32) -> Result<()> {
        let w = self.w;
        if self.task.is_some() {
            if id == 0 {
                msg(
                    w,
                    "Đang xử lý yêu cầu. Hãy chờ kết quả trước khi đóng.",
                    MB_OK,
                );
            }
            return Ok(());
        }
        if id == BODY {
            if let Some(i) = self.index {
                let body = read(item(w, BODY));
                if body != self.stories[i].drafts[self.ch as usize] {
                    self.stories[i].drafts[self.ch as usize] = body;
                    self.review = None;
                    self.update();
                }
            }
            return Ok(());
        }
        if id == CSV {
            let Some(path) = pick_csv(w)? else {
                return Ok(());
            };
            let topic = (self.filter - FILTER - 1).try_into().ok();
            let plan = agent::feed::Plan::read(&path, topic)?;
            let summary = plan.summary(&self.c);
            if !self.c.search() {
                msg(
                    w,
                    &format!(
                        "{summary}\n\nĐã kiểm tra ngoại tuyến. Cần cấu hình X và mở ở chế độ bình thường để quét."
                    ),
                    MB_OK | MB_ICONINFORMATION,
                );
                return Ok(());
            }
            let prompt = format!(
                "{summary}\n\nLần quét này có thể phát sinh phí API và thay thế các bản nháp hiện tại. Tiếp tục?"
            );
            if msg(w, &prompt, MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION) == IDYES {
                self.work("Đang lấy bài từ X theo danh sách CSV…", move |c| {
                    let t = now();
                    let (rows, warn) = agent::scan_csv(&WinHttp, &c, t, &plan)?;
                    Ok(Update::Found(rows, warn, t, true))
                });
            }
            return Ok(());
        }
        if id == 0 || id == SCAN || id == DEMO {
            if id == SCAN && !self.c.search() {
                return self.setup();
            }
            if !self.sample
                && self
                    .stories
                    .iter()
                    .any(|s| s.drafts.iter().any(|d| !d.trim().is_empty()))
                && msg(
                    w,
                    "Thao tác này sẽ bỏ các bản nháp trong phiên. Tiếp tục?",
                    MB_YESNO | MB_DEFBUTTON2,
                ) != IDYES
            {
                return Ok(());
            }
            self.review = None;
            match id {
                0 => unsafe {
                    DestroyWindow(w);
                },
                SCAN => self.work("Đang quét ba nhóm chủ đề trên X…", |c| {
                    let t = now();
                    let (v, msg) = agent::scan(&WinHttp, &c, t)?;
                    Ok(Update::Found(v, msg, t, false))
                }),
                _ => {
                    self.stamp = now();
                    self.sample = true;
                    self.csv = false;
                    self.stories = agent::demo(self.stamp);
                    self.filter = FILTER;
                    self.list();
                }
            }
            return Ok(());
        }
        if id == SETTINGS {
            return self.setup();
        }
        if (FILTER..FILTER + 4).contains(&id) {
            self.filter = id;
            self.list();
            return Ok(());
        }
        if id == LIST {
            self.select();
            return Ok(());
        }
        let Some(i) = self.index else { return Ok(()) };
        let ch = self.ch;
        let s = &self.stories[i];
        match id {
            LINK if !s.post.sample => unsafe {
                ShellExecuteW(
                    w,
                    wide("open").as_ptr(),
                    wide(&s.post.url()).as_ptr(),
                    null(),
                    null(),
                    SW_SHOW,
                );
            },
            RIGHTS => {
                self.stories[i].rights = send(w, RIGHTS, BM_GETCHECK, 0, 0) == 1;
                self.update();
            }
            TRANSLATE => {
                if s.drafts.iter().any(|v| !v.is_empty())
                    && msg(
                        w,
                        "Thay hai bản nháp bằng bản dịch mới?",
                        MB_YESNO | MB_DEFBUTTON2,
                    ) != IDYES
                {
                    return Ok(());
                }
                let s = s.clone();
                self.work(
                    "Đang kiểm tra bài gốc và dịch với OpenAI…",
                    move |c| agent::translate(&WinHttp, &c, &s, now()).map(Update::Drafts),
                )
            }
            SHORT | FACEBOOK => {
                self.ch = if id == SHORT { Channel::X } else { Channel::Fb };
                self.edit();
            }
            COPY if self.review.is_some() => {
                self.review = None;
                self.update();
            }
            COPY => {
                if !copy(w, &s.post.compose(&s.drafts[ch as usize])) {
                    return Err("Không thể sao chép.".into());
                }
                self.status("Đã sao chép nội dung kèm nguồn.")
            }
            SEND => {
                if let Some(approved) = self.review.take() {
                    if msg(
                        w,
                        &format!("Đăng công khai bản đã duyệt lên {}?", self.c.target(ch)),
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                    ) != IDYES
                    {
                        self.update();
                        return Ok(());
                    }
                    let s = s.clone();
                    self.work(
                        "Đang xác minh bài gốc, tài khoản và gửi bài…",
                        move |c| {
                            agent::publish(&WinHttp, &c, &s, ch, &approved, now()).map(Update::Sent)
                        },
                    );
                } else {
                    self.review = Some(agent::preview(s, ch)?);
                    send(w, BODY, EM_SETSEL, 0, 0);
                    send(w, BODY, EM_SCROLLCARET, 0, 0);
                    self.update();
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn run(config: Config) -> Result<()> {
    // SAFETY: all controls and GDI objects are created, used, and released
    // on the thread that pumps this window's messages.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let mut work = RECT::default();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let (sw, sh) = (work.right - work.left, work.bottom - work.top);
        let dpi = (GetDpiForSystem() as i32)
            .min(sw * 96 / 950)
            .min(sh * 96 / 690)
            .max(60);
        VIEW.with_borrow_mut(|v| v.init(dpi));
        let class = wide("BanTinVietRust");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let (width, height) = (scale(1240).min(sw - 8), scale(835).min(sh - 8));
        let w = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class.as_ptr(),
            wide("Bản tin Việt  •  Rust").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            work.left + (sw - width) / 2,
            work.top + (sh - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if w.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        controls(w)?;
        let mut desk = Desk::new(w, config);
        desk.list();
        ShowWindow(w, SW_SHOW);
        if SetTimer(w, 1, 150, None) == 0 {
            return Err("Không thể tạo bộ đếm giờ.".into());
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            match m.message {
                EVENT if m.hwnd == w => {
                    if let Err(e) = desk.event(m.wParam as i32) {
                        msg(w, &e.message, MB_OK | MB_ICONWARNING);
                    }
                }
                RESIZE if m.hwnd == w => layout(w),
                WM_TIMER if m.hwnd == w => desk.poll(),
                _ => {
                    if IsDialogMessageW(w, &m) == 0 {
                        TranslateMessage(&m);
                        DispatchMessageW(&m);
                    }
                }
            }
        }
        VIEW.with_borrow(|v| v.release());
    }
    Ok(())
}
