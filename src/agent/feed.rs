//! Rust adaptation of ChineseLsh/x-feed-digest's account import and batch
//! workflow. See third_party/x-feed-digest/LICENSE and THIRD_PARTY.txt.
//! The only fields accepted as inputs to X are validated handles or numeric IDs.
use crate::http::Result;
use std::{collections::HashSet, fs::File, io::Read, path::Path};

const MAX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ITEMS: usize = 500;
const ACCOUNTS_PER_QUERY: usize = 18;
const POSTS_PER_LOOKUP: usize = 100;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Accounts,
    Posts,
}

pub struct Batch {
    pub topic: usize,
    pub keys: Vec<String>,
}
pub struct Plan {
    pub kind: Kind,
    pub batches: Vec<Batch>,
    pub counts: [usize; 3],
}
impl Plan {
    pub fn read(path: &Path, fallback: Option<usize>) -> Result<Self> {
        let mut data = Vec::new();
        File::open(path)?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut data)?;
        if data.len() as u64 > MAX_BYTES {
            return Err("CSV vượt 4 MiB. Hãy chia tệp.".into());
        }
        Self::parse(
            std::str::from_utf8(&data).map_err(|_| "Lưu CSV dạng UTF-8 rồi thử lại.")?,
            fallback,
        )
    }
    pub fn parse(text: &str, fallback: Option<usize>) -> Result<Self> {
        let text = text.trim_start_matches('\u{feff}');
        let first = text.lines().next().unwrap_or("");
        let delim = if first.matches('\t').count() > first.matches(',').count() {
            '\t'
        } else {
            ','
        };
        let mut rows = Rows(text.chars().peekable(), delim);
        let mut header = rows.next_row()?.ok_or("CSV thiếu tiêu đề.")?;
        for name in &mut header {
            *name = name
                .trim()
                .trim_start_matches('\u{feff}')
                .to_ascii_lowercase();
        }
        let column = |key: &str| header.iter().position(|name| name == key);
        let (kind, key, batch_size) = if let Some(id) = column("tweet_id") {
            (Kind::Posts, id, POSTS_PER_LOOKUP)
        } else {
            let col = ["handle", "username", "screen_name"]
                .iter()
                .find_map(|k| column(k))
                .ok_or("Cần cột Handle, username, screen_name hoặc tweet_id.")?;
            (Kind::Accounts, col, ACCOUNTS_PER_QUERY)
        };
        let topic_col = column("topic");
        let mut seen = HashSet::new();
        let mut groups: [Vec<String>; 3] = Default::default();
        let mut record = 1;
        while let Some(row) = rows.next_row()? {
            record += 1;
            if row.iter().all(|f| f.trim().is_empty()) {
                continue;
            }
            if row.len() != header.len() {
                return Err(format!("CSV sai số cột tại bản ghi {record}.").into());
            }
            let raw = row[key].trim();
            if raw.is_empty() {
                continue;
            }
            let value = match kind {
                Kind::Accounts => {
                    let name = raw.strip_prefix('@').unwrap_or(raw);
                    if !super::handle(name) {
                        return Err(
                            format!("Tên tài khoản không hợp lệ tại bản ghi {record}.").into()
                        );
                    }
                    name.to_ascii_lowercase()
                }
                Kind::Posts => {
                    if raw.len() > 20 || !super::digits(raw) || raw.starts_with('0') {
                        return Err(format!("tweet_id không hợp lệ tại bản ghi {record}.").into());
                    }
                    raw.to_owned()
                }
            };
            let label = topic_col
                .map(|i| row[i].trim().to_ascii_lowercase())
                .unwrap_or_default();
            let topic = match label.as_str() {
                "tech" => 0,
                "world" => 1,
                "biz" => 2,
                "" => fallback
                    .filter(|&v| v < 3)
                    .ok_or("Hãy chọn một trong ba chủ đề trước khi nạp CSV chưa có cột Topic.")?,
                _ => {
                    return Err(format!(
                        "Topic tại bản ghi {record} phải là tech, world hoặc biz."
                    )
                    .into());
                }
            };
            if seen.insert(value.clone()) {
                if seen.len() > MAX_ITEMS {
                    return Err("Tối đa 500 tài khoản hoặc ID mỗi lần. Hãy chia nhỏ CSV.".into());
                }
                groups[topic].push(value);
            }
        }
        if seen.is_empty() {
            return Err("CSV không có tài khoản hoặc ID bài.".into());
        }
        let counts = groups.each_ref().map(Vec::len);
        let mut batches = Vec::new();
        for (topic, group) in groups.into_iter().enumerate() {
            for part in group.chunks(batch_size) {
                batches.push(Batch {
                    topic,
                    keys: part.to_vec(),
                });
            }
        }
        Ok(Self {
            kind,
            batches,
            counts,
        })
    }
    pub fn summary(&self, c: &super::Config) -> String {
        let (label, n) = match self.kind {
            Kind::Accounts => ("tài khoản", self.batches.len() * c.pages * c.per_page),
            Kind::Posts => ("ID bài", self.counts.iter().sum()),
        };
        let [tech, world, biz] = self.counts;
        format!(
            "{} {label} riêng biệt · {} nhóm truy vấn\nAI & công nghệ  {tech}    Quốc tế  {world}    Kinh tế  {biz}\n\nĐọc tối đa {n} kết quả từ X. Chỉ lấy bài trong 24 giờ qua. Dữ liệu văn bản trong CSV không được dùng làm bài gốc.",
            tech + world + biz,
            self.batches.len()
        )
    }
}

// Read one logical CSV record at a time. Escaped quotes, quoted line breaks,
// UTF-8 BOM, tab separated lists and both LF/CRLF are supported.
struct Rows<'a>(std::iter::Peekable<std::str::Chars<'a>>, char);
impl Rows<'_> {
    fn next_row(&mut self) -> Result<Option<Vec<String>>> {
        if self.0.peek().is_none() {
            return Ok(None);
        }
        let mut row = Vec::new();
        loop {
            if row.len() >= 256 {
                return Err("CSV quá nhiều cột.".into());
            }
            let mut field = String::new();
            if self.0.next_if_eq(&'"').is_some() {
                loop {
                    match self.0.next() {
                        None => return Err("CSV thiếu dấu ngoặc kép đóng.".into()),
                        Some('"') if self.0.next_if_eq(&'"').is_none() => break,
                        Some(ch) => field.push(ch),
                    }
                }
            } else {
                while let Some(ch) = self
                    .0
                    .next_if(|ch| !matches!(ch, '\n' | '\r') && *ch != self.1)
                {
                    if ch == '"' {
                        return Err("Dấu ngoặc kép không hợp lệ trong CSV.".into());
                    }
                    field.push(ch)
                }
            }
            row.push(field);
            match self.0.next() {
                Some(d) if d == self.1 => continue,
                Some('\r') => {
                    self.0.next_if_eq(&'\n');
                }
                None | Some('\n') => {}
                _ => return Err("Ký tự thừa sau dấu ngoặc kép trong CSV.".into()),
            }
            return Ok(Some(row));
        }
    }
}
