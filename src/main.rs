#![windows_subsystem = "windows"]
mod agent;
mod http;
mod ledger;
mod platform;
mod x_text;
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
enum Channel {
    Fb,
    X,
}
impl Channel {
    fn key(self) -> &'static str {
        match self {
            Self::Fb => "fb",
            Self::X => "x",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Fb => "Fanpage",
            Self::X => "X",
        }
    }
}
mod ui;
fn start() -> http::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let home = std::env::current_exe()?
        .parent()
        .ok_or("Không xác định được thư mục ứng dụng.")?
        .to_owned();
    match args.as_slice() {
        [] => ui::run(agent::Config::load(&home, false)?),
        [arg] if arg == "--demo" => ui::run(agent::Config::load(&home, true)?),
        [op, id, k, remote]
            if op == "--resolve"
                && agent::digits(id)
                && (remote == "unsent" || agent::valid_id(remote)) =>
        {
            let ch = match k.as_str() {
                "x" => Channel::X,
                "fb" => Channel::Fb,
                _ => return Err("Chọn x hoặc fb.".into()),
            };
            let db = ledger::Ledger::open(&home.join("history.sqlite3"))?;
            db.resolve(id, ch, (remote != "unsent").then_some(remote.as_str()))?;
            ui::report("Đã đối chiếu lịch sử.");
            Ok(())
        }
        _ => Err("Tham số hợp lệ: --demo hoặc --resolve ID_NGUỒN x|fb ID_BÀI|unsent".into()),
    }
}
fn main() {
    if let Err(e) = start() {
        ui::report(&e.message);
    }
}
