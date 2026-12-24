use super::*;
pub(super) const WHITE: u32 = 0xffffff;
pub(super) const INK: u32 = 0x2e3020;
const GREEN: u32 = 0x52630a;
const DARK: u32 = 0x2c2f10;
const MUTED: u32 = 0x686d54;
const MINT: u32 = 0xdef3e6;
const PAGE: u32 = 0xf5f7f4;
const LINE: u32 = 0xdde5e0;
const RED: u32 = 0x2b36ac;

#[derive(Default)]
pub(super) struct View {
    pub dpi: i32,
    pub fonts: [HFONT; 5],
    pub filter: i32,
    pub short: bool,
    pub rows: Vec<agent::Post>,
    pub badge: String,
    pub subtitle: String,
    pub author: String,
    pub count: String,
    pub long: bool,
    pub credit: String,
    pub status: String,
}
impl View {
    pub fn init(&mut self, dpi: i32) {
        self.dpi = dpi;
        self.fonts =
            [(13, 400), (16, 400), (14, 600), (21, 650), (30, 700)].map(|(size, weight)| unsafe {
                CreateFontW(
                    -size * dpi / 96,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    wide("Segoe UI").as_ptr(),
                )
            });
    }
    pub fn release(&self) {
        for f in self.fonts {
            unsafe {
                DeleteObject(f);
            }
        }
    }
}
struct Canvas<'a> {
    dc: HDC,
    v: &'a View,
    ox: i32,
    oy: i32,
}
impl Canvas<'_> {
    fn r(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        let sc = |p| p * self.v.dpi / 96;
        RECT {
            left: self.ox + sc(x),
            top: self.oy + sc(y),
            right: self.ox + sc(x + w),
            bottom: self.oy + sc(y + h),
        }
    }
    fn fill(&self, mut r: RECT, c: u32) {
        unsafe {
            SetDCBrushColor(self.dc, c);
            FillRect(self.dc, &raw mut r, GetStockObject(DC_BRUSH));
        }
    }
    fn label(&self, mut r: RECT, s: &str, font: usize, c: u32, flags: u32) {
        unsafe {
            let old = SelectObject(self.dc, self.v.fonts[font]);
            SetTextColor(self.dc, c);
            SetBkMode(self.dc, TRANSPARENT as i32);
            DrawTextW(
                self.dc,
                wide(s).as_ptr(),
                -1,
                &mut r,
                flags | DT_NOPREFIX | DT_END_ELLIPSIS | DT_SINGLELINE | DT_VCENTER,
            );
            SelectObject(self.dc, old);
        }
    }
    fn area(&self, w: i32, h: i32) {
        let left = w * 41 / 100;
        let end = w - 44;
        let x = left + 40;
        let line = 193 + (h / 6).clamp(85, 180);
        let v = self.v;
        self.fill(self.r(0, 0, w + 2, h + 2), PAGE);
        self.fill(self.r(0, 0, w + 2, 62), DARK);
        self.fill(self.r(26, 16, 31, 30), 0xccf4ad);
        for (i, n) in [18, 13, 8].iter().enumerate() {
            self.fill(self.r(33, 23 + i as i32 * 7, *n, 3), DARK)
        }
        self.label(self.r(70, 7, 232, 46), "Bản tin Việt", 3, WHITE, 0);
        self.label(
            self.r(w - 559, 12, 242, 37),
            &v.badge,
            2,
            0xccf4ad,
            DT_RIGHT,
        );
        self.label(
            self.r(25, 71, w - 399, 42),
            "Nổi bật trong 24 giờ",
            4,
            INK,
            0,
        );
        self.label(self.r(27, 112, w - 399, 22), &v.subtitle, 0, MUTED, 0);
        self.fill(self.r(left + 20, 140, w - left - 45, h - 186), WHITE);
        self.label(self.r(x, 146, end - x - 116, 36), &v.author, 2, INK, 0);
        self.fill(self.r(x - 1, 189, end - x + 2, line - 190), LINE);
        self.fill(self.r(x, line + 46, end - x, 1), LINE);
        self.label(
            self.r(x + 280, line + 54, end - x - 280, 34),
            &v.count,
            0,
            if v.long { RED } else { MUTED },
            DT_RIGHT,
        );
        self.fill(self.r(x - 1, line + 99, end - x + 2, h - line - 256), LINE);
        self.fill(self.r(x - 1, h - 157, end - x + 2, 54), 0xf2f9f5);
        for (i, s) in v.credit.lines().take(2).enumerate() {
            self.label(
                self.r(x + 9, h - 152 + i as i32 * 21, end - x - 17, 22),
                s,
                0,
                GREEN,
                0,
            );
        }
        if v.rows.is_empty() {
            self.label(
                self.r(32, 205, left - 38, 50),
                "Không có bài phù hợp",
                2,
                MUTED,
                DT_CENTER,
            );
        }
        self.fill(self.r(0, h - 38, w + 1, 39), 0xe7efeb);
        self.label(self.r(26, h - 38, w - 53, 38), &v.status, 2, INK, 0);
    }
    fn card(&self, r: RECT, p: &agent::Post, sel: bool) {
        let w = (r.right - r.left) * 96 / self.v.dpi;
        self.fill(r, WHITE);
        if sel {
            self.fill(self.r(0, 0, w, 107), MINT);
            self.fill(self.r(0, 0, 4, 107), GREEN);
        }
        self.fill(self.r(0, 107, w, 1), LINE);
        let tint = [GREEN, 0x9e5427, 0x205587][p.topic];
        self.label(self.r(15, 7, 146, 23), TOPICS[p.topic], 2, tint, 0);
        self.label(
            self.r(162, 7, w - 178, 23),
            &format!("@{}   {}", p.handle, local(p.created)),
            0,
            MUTED,
            DT_RIGHT,
        );
        let excerpt = p
            .body
            .split_whitespace()
            .take(70)
            .collect::<Vec<_>>()
            .join(" ");
        let mut line = self.r(15, 33, w - 32, 41);
        unsafe {
            let old = SelectObject(self.dc, self.v.fonts[1]);
            SetTextColor(self.dc, INK);
            DrawTextW(
                self.dc,
                wide(&excerpt).as_ptr(),
                -1,
                &mut line,
                DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            SelectObject(self.dc, old);
        }
        self.label(
            self.r(15, 78, w - 146, 23),
            &format!("{} thích    ·    {} đăng lại", p.likes, p.shares),
            0,
            MUTED,
            0,
        );
        self.label(
            self.r(w - 140, 78, 124, 23),
            &format!("{} điểm", p.score),
            2,
            GREEN,
            DT_RIGHT,
        );
    }
}

pub(super) fn background(w: HWND) {
    // SAFETY: all paint handles are scoped to BeginPaint/EndPaint.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(w, &mut ps);
        let r = rect(w);
        VIEW.with_borrow(|v| {
            let c = Canvas {
                v,
                dc,
                ox: 0,
                oy: 0,
            };
            c.area(r.right * 96 / v.dpi, r.bottom * 96 / v.dpi);
        });
        EndPaint(w, &ps);
    }
}
pub(super) fn control(info: &DRAWITEMSTRUCT) {
    let r = info.rcItem;
    let id = info.CtlID as i32;
    VIEW.with_borrow(|v| {
        let c = Canvas {
            v,
            dc: info.hDC,
            ox: r.left,
            oy: r.top,
        };
        let selected = info.itemState & ODS_SELECTED != 0;
        if id == LIST {
            if let Some(p) = v.rows.get(info.itemID as usize) {
                c.card(r, p, selected);
            }
            return;
        }
        let active = id == v.filter || id == if v.short { SHORT } else { FACEBOOK };
        let (bg, fg) = if info.itemState & ODS_DISABLED != 0 {
            (0xe9efec, 0x788578)
        } else if selected {
            (DARK, WHITE)
        } else if id == SCAN || id == SEND || id == TRANSLATE {
            (GREEN, WHITE)
        } else if id == DEMO || id == SETTINGS {
            (0x45532d, WHITE)
        } else if active {
            (DARK, WHITE)
        } else {
            (0xecf1ef, INK)
        };
        c.fill(r, bg);
        c.label(r, &read(info.hwndItem), 2, fg, DT_CENTER);
        if info.itemState & ODS_FOCUS != 0 {
            unsafe {
                DrawFocusRect(info.hDC, &r);
            }
        }
    });
}
