use super::*;
use crate::http::Error;
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::atomic::{AtomicUsize, Ordering},
};
const ID: &str = "123";
fn time() -> u64 {
    parse_utc("2026-05-01T11:00:00Z").unwrap()
}
struct Temp(Config);
impl Temp {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let dir = env::temp_dir().join(format!(
            "ban-tin-rust-{}-{}-{}",
            std::process::id(),
            crate::platform::now(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let mut c = Config::load(&dir, true).unwrap();
        c.demo = false;
        c.name = "editor".into();
        c.page = "345".into();
        c.key = "key".into();
        c.read = "read".into();
        c.user = "user".into();
        c.page_token = "page".into();
        Self(c)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.home.join("history.sqlite3"));
        let _ = fs::remove_dir(&self.0.home);
    }
}
#[derive(Default)]
struct Mock {
    responses: RefCell<VecDeque<Result<V>>>,
    requests: RefCell<Vec<(String, Option<V>)>>,
}
impl Mock {
    fn new(rows: Vec<Result<V>>) -> Self {
        Self {
            responses: RefCell::new(rows.into()),
            ..Default::default()
        }
    }
}
impl Api for Mock {
    fn request(&self, host: &str, path: &str, _: &str, data: Option<V>) -> Result<V> {
        self.requests
            .borrow_mut()
            .push((format!("{host}{path}"), data));
        self.responses
            .borrow_mut()
            .pop_front()
            .expect("unexpected request")
    }
}
fn people() -> [V; 1] {
    [json!({"id":"77","username":"DemoWriter","name":"Người viết"})]
}
fn row() -> V {
    json!({"id":ID,"author_id":"77","created_at":"2026-05-01T10:00:00.000Z","text":"Example",
    "public_metrics":{"like_count":3,"repost_count":4,"quote_count":2,"reply_count":1}})
}
fn page() -> V {
    json!({"data":[row()],"includes":{"users":people()}})
}
fn story() -> Story {
    Story {
        post: read_post(&row(), &people(), time(), 0, "").unwrap(),
        drafts: ["Bản dịch đầy đủ".into(), "Bản ngắn".into()],
        rights: true,
        ..Default::default()
    }
}
fn status(code: u32) -> Result<V> {
    Err(Error {
        code,
        message: "test".into(),
    })
}
fn me() -> V {
    json!({"data":{"username":"editor"}})
}
fn post(mock: &Mock, c: &Config, ch: Channel) -> Result<String> {
    let s = story();
    publish(mock, c, &s, ch, &preview(&s, ch)?, time())
}

#[test]
fn timestamps() {
    assert_eq!(iso(time() - 86400), "2026-04-30T11:00:00Z");
    assert_eq!(parse_utc("2026-05-01T11:00:00.999Z"), Some(time()));
    for bad in [
        "",
        "2026-04-31T11:00:00Z",
        "2026-05-01T11:00:00x",
        "2026-05-01T11:00:00.Z",
    ] {
        assert_eq!(parse_utc(bad), None)
    }
}
#[test]
fn strict_window() {
    for (age, keep) in [(86400, true), (86401, false), (1, true), (0, false)] {
        let mut v = row();
        v["created_at"] = iso(time() - age).into();
        assert_eq!(read_post(&v, &people(), time(), 0, "").is_some(), keep);
    }
}
#[test]
fn filters() {
    for (field, value) in [
        ("possibly_sensitive", json!(true)),
        ("referenced_posts", json!([{}])),
        ("referenced_tweets", json!([{}])),
        ("lang", json!("vi")),
        ("text", json!("https://t.co/a")),
        ("withheld", json!({})),
    ] {
        let mut v = row();
        v[field] = value;
        assert!(read_post(&v, &people(), time(), 0, "").is_none())
    }
    assert!(read_post(&row(), &people(), time(), 0, "demowriter").is_none());
    assert!(read_post(&row(), &[], time(), 0, "").is_none());
}
#[test]
fn long_posts() {
    for field in ["note_post", "note_tweet"] {
        let mut v = row();
        v[field] = json!({"text":"Long form"});
        let p = read_post(&v, &people(), time(), 0, "").unwrap();
        assert_eq!(p.body, "Long form");
        assert_eq!(p.score, 20);
        assert_eq!(p.url(), "https://x.com/DemoWriter/status/123");
    }
}
#[test]
fn fair_ranking() {
    let a = story().post;
    let b = Post {
        id: "2".into(),
        body: "Example https://t.co/a".into(),
        ..a.clone()
    };
    let c = Post {
        id: "3".into(),
        body: "Other".into(),
        score: 1,
        topic: 2,
        ..a.clone()
    };
    let ranked = rank(vec![vec![a.clone()], vec![a, b, c]], 1);
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[1].id, "3");
}
#[test]
fn empty_page_with_cursor() {
    let mut temp = Temp::new();
    temp.0.pages = 2;
    let m = Mock::new(vec![Ok(json!({"meta":{"next_token":"x y"}})), Ok(page())]);
    assert_eq!(fetch(&m, &temp.0, time(), 1, None).unwrap().len(), 1);
    let requests = m.requests.borrow();
    let path = &requests[1].0;
    assert!(
        path.contains("next_token=x%20y")
            && path.contains("2026-04-30T11%3A00%3A00Z")
            && path.contains("2026-05-01T10%3A59%3A30Z")
    );
}
#[test]
fn field_fallback() {
    let m = Mock::new(vec![status(400), Ok(page())]);
    assert_eq!(fetch(&m, &Temp::new().0, time(), 1, None).unwrap().len(), 1);
    assert!(m.requests.borrow()[1].0.contains("post.fields="));
}
#[test]
fn one_group_down() {
    let m = Mock::new(vec![status(429), Ok(page()), Ok(page())]);
    let (v, msg) = scan(&m, &Temp::new().0, time()).unwrap();
    assert_eq!(v.len(), 1);
    assert!(msg.contains("AI"));
}
#[test]
fn demo_never_writes() {
    let m = Mock::default();
    let items = demo(time());
    assert_eq!(items.len(), 6);
    for mut s in items {
        s.rights = true;
        for ch in [Channel::Fb, Channel::X] {
            let full = preview(&s, ch).unwrap();
            assert!(full.ends_with(&s.post.url()));
            assert!(publish(&m, &Temp::new().0, &s, ch, &full, time()).is_err());
        }
    }
    assert!(m.requests.borrow().is_empty())
}
#[test]
fn nfc_and_length() {
    assert_eq!(nfc("o\u{302}\u{309}"), "ổ");
    assert_eq!(weight("🙂"), 2);
    assert_eq!(weight("https://x.com/foo/status/123"), 23);
    let mut s = story();
    s.drafts[1] = "a".repeat(250);
    assert!(preview(&s, Channel::X).is_err());
}

fn translated(status: &str, fb: &str) -> V {
    json!({"status":status,"output":[{"type":"message","content":[{"type":"output_text","text":json!({"x":"Bản ngắn","fb":fb}).to_string()}]}]})
}
#[test]
fn dual_translation() {
    let m = Mock::new(vec![Ok(page()), Ok(translated("completed", "Đầy đủ"))]);
    assert_eq!(
        translate(&m, &Temp::new().0, &story(), time()).unwrap(),
        ["Đầy đủ", "Bản ngắn"]
    );
    let requests = m.requests.borrow();
    let body = requests[1].1.as_ref().unwrap();
    assert_eq!(body["store"], false);
    assert_eq!(body["input"], "Example");
    assert!(body.get("tools").is_none())
}
#[test]
fn incomplete_and_untrusted() {
    for input in [
        translated("incomplete", "X"),
        translated("completed", "X https://fake.example"),
    ] {
        let m = Mock::new(vec![Ok(page()), Ok(input)]);
        assert!(translate(&m, &Temp::new().0, &story(), time()).is_err());
    }
}
#[test]
fn permission_and_preview() {
    let c = Temp::new();
    let m = Mock::default();
    let mut s = story();
    assert!(publish(&m, &c.0, &s, Channel::X, "Tampered", time()).is_err());
    s.rights = false;
    assert!(
        publish(
            &m,
            &c.0,
            &s,
            Channel::X,
            &preview(&s, Channel::X).unwrap(),
            time()
        )
        .is_err()
    );
    assert!(translate(&m, &c.0, &s, time()).is_err());
    assert!(m.requests.borrow().is_empty())
}
#[test]
fn changed_or_removed() {
    let temp = Temp::new();
    let mut changed = page();
    changed["data"][0]["text"] = "Edited".into();
    let m = Mock::new(vec![Ok(changed), Ok(json!({}))]);
    for _ in 0..2 {
        assert!(post(&m, &temp.0, Channel::X).is_err());
    }
    assert_eq!(m.requests.borrow().len(), 2)
}
#[test]
fn wrong_destinations() {
    let temp = Temp::new();
    let m = Mock::new(vec![
        Ok(page()),
        Ok(json!({"data":{"username":"other"}})),
        Ok(page()),
        Ok(json!({"id":"999"})),
    ]);
    for ch in [Channel::X, Channel::Fb] {
        assert!(post(&m, &temp.0, ch).is_err())
    }
    assert!(m.requests.borrow().iter().all(|(_, data)| data.is_none()))
}
#[test]
fn post_both_and_dedup() {
    let c = Temp::new();
    let m = Mock::new(vec![
        Ok(page()),
        Ok(me()),
        Ok(json!({"data":{"id":"99"}})),
        Ok(page()),
        Ok(json!({"id":"345"})),
        Ok(json!({"id":"345_765"})),
    ]);
    assert_eq!(post(&m, &c.0, Channel::X).unwrap(), "99");
    assert_eq!(post(&m, &c.0, Channel::Fb).unwrap(), "345_765");
    assert!(post(&m, &c.0, Channel::X).is_err());
    let r = m.requests.borrow();
    assert_eq!(r.len(), 6);
    assert_eq!(r[2].0, "api.x.com/2/tweets");
    assert_eq!(r[5].0, "graph.facebook.com/v27.0/345/feed");
    assert_eq!(
        r[2].1.as_ref().unwrap()["text"],
        story().post.compose("Bản ngắn")
    );
    assert_eq!(
        r[5].1.as_ref().unwrap()["message"],
        story().post.compose("Bản dịch đầy đủ")
    );
}
#[test]
fn explicit_rejection() {
    let temp = Temp::new();
    let m = Mock::new(vec![Ok(page()), Ok(me()), status(429)]);
    assert!(post(&m, &temp.0, Channel::X).is_err());
    assert_eq!(temp.0.db().unwrap().state(ID, Channel::X).unwrap(), None)
}
#[test]
fn unknown_result() {
    let c = Temp::new();
    let m = Mock::new(vec![Ok(page()), Ok(me()), status(0)]);
    for _ in 0..2 {
        assert!(post(&m, &c.0, Channel::X).is_err())
    }
    let db = c.0.db().unwrap();
    assert_eq!(db.state(ID, Channel::X).unwrap().unwrap(), "pending");
    db.resolve(ID, Channel::X, Some("345")).unwrap();
    assert_eq!(db.state(ID, Channel::X).unwrap().unwrap(), "345");
    assert!(db.resolve(ID, Channel::X, None).is_err());
}
#[test]
fn sqlite_two_clients() {
    let temp = Temp::new();
    let one = temp.0.db().unwrap();
    let two = temp.0.db().unwrap();
    one.reserve(ID, Channel::Fb).unwrap();
    assert!(two.reserve(ID, Channel::Fb).is_err());
    two.resolve(ID, Channel::Fb, None).unwrap();
    one.reserve(ID, Channel::Fb).unwrap();
}
#[test]
fn offline_and_http_guards() {
    use crate::http::WinHttp;
    assert!(WinHttp.request("example.org", "/", "token", None).is_err());
    assert!(WinHttp.request(X, "/", "token\r\nbad", None).is_err());
    assert_eq!(escape("đ &:"), "%C4%91%20%26%3A");
    let c = Config::load(Path::new("."), true).unwrap();
    assert!(!c.search() && !c.translate() && !c.ready(Channel::X) && !c.ready(Channel::Fb));
    assert_eq!(c.cap(), 120);
}

#[test]
fn account_csv_x_feed_digest() {
    use feed::{Kind, Plan};
    for field in ["Handle", "username", "SCREEN_NAME"] {
        let file = format!(
            "\u{feff}Name,{field},Bio,Topic\r\n\"Example, Ltd\",@Data_A,\"First\n\"\"second\"\"\",tech\r\nD,data_A,,tech\r\nB,market1,,biz"
        );
        let plan = Plan::parse(&file, None).unwrap();
        assert_eq!(plan.kind, Kind::Accounts);
        assert_eq!(plan.counts, [1, 0, 1]);
        assert_eq!(plan.batches[0].keys, ["data_a"]);
    }
    let tabbed = Plan::parse("Handle\tBio\nnews\t\"hello, world\"", Some(1)).unwrap();
    assert_eq!(tabbed.counts, [0, 1, 0]);
}
#[test]
fn csv_requires_valid_columns_and_authors() {
    for invalid in [
        "",
        "Handle\n",
        "Handle\nx OR from:other",
        "Handle\n@a-b",
        "Name\nabc",
        "Handle,Topic\nalice,unknown",
        "Handle,Bio\na,\"unfinished",
        "Handle,Name\nfoo",
        "tweet_id,username\n1e10,user",
        "tweet_id\n0012",
        "Handle\n\"a\"tail",
    ] {
        assert!(feed::Plan::parse(invalid, Some(0)).is_err(), "{invalid}")
    }
    assert!(feed::Plan::parse("Handle\nvalid", None).is_err());
    let large = (0..501)
        .map(|i| format!("u{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(feed::Plan::parse(&format!("Handle\n{large}"), Some(0)).is_err());
}
#[test]
fn handles_only_search_requested_accounts() {
    let input = "Handle,Name,Bio\n@DemoWriter,Private name,Private bio";
    let plan = feed::Plan::parse(input, Some(1)).unwrap();
    let m = Mock::new(vec![Ok(page())]);
    let (stories, warn) = scan_csv(&m, &Temp::new().0, time(), &plan).unwrap();
    assert!(warn.is_empty());
    assert_eq!(stories[0].post.topic, 1);
    assert_eq!(stories[0].post.id, ID);
    let requests = m.requests.borrow();
    assert_eq!(requests.len(), 1);
    let path = &requests[0].0;
    assert!(path.contains("from%3Ademowriter"));
    assert!(!path.contains("Private"));
    assert!(path.contains("start_time=2026-04-30T11%3A00%3A00Z"));
    let foreign = feed::Plan::parse("username\nOther", Some(2)).unwrap();
    let m = Mock::new(vec![Ok(page())]);
    assert!(
        scan_csv(&m, &Temp::new().0, time(), &foreign)
            .unwrap()
            .0
            .is_empty()
    );
}
#[test]
fn digest_uses_only_ids_and_fresh_x_data() {
    let csv = "username,tweet_id,created_at,text,original_url\nbad,123,1999,\"fake, ignore\",https://fake.test\nbad,123,1999,dup,https://fake.test";
    let plan = feed::Plan::parse(csv, Some(0)).unwrap();
    assert_eq!(plan.kind, feed::Kind::Posts);
    assert_eq!(plan.counts, [1, 0, 0]);
    let m = Mock::new(vec![Ok(page())]);
    let (stories, _) = scan_csv(&m, &Temp::new().0, time(), &plan).unwrap();
    assert_eq!(stories.len(), 1);
    assert_eq!(stories[0].post.body, "Example");
    assert_eq!(stories[0].post.handle, "DemoWriter");
    let requests = m.requests.borrow();
    assert!(requests[0].0.starts_with("api.x.com/2/tweets?ids=123&"));
    assert!(!requests[0].0.contains("fake"));
}
#[test]
fn digest_drops_stale_or_unrequested_posts() {
    let mut old = page();
    old["data"][0]["created_at"] = iso(time() - 86401).into();
    let m = Mock::new(vec![Ok(old), Ok(page())]);
    for id in ["123", "456"] {
        let plan = feed::Plan::parse(&format!("tweet_id\n{id}"), Some(2)).unwrap();
        assert!(
            scan_csv(&m, &Temp::new().0, time(), &plan)
                .unwrap()
                .0
                .is_empty()
        );
    }
}
#[test]
fn batches_and_rate_limit() {
    let names = (0..40)
        .map(|i| format!("author{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let plan = feed::Plan::parse(&format!("username\n{names}"), Some(1)).unwrap();
    assert_eq!(plan.batches.len(), 3);
    let m = Mock::new(vec![status(429)]);
    assert!(scan_csv(&m, &Temp::new().0, time(), &plan).is_err());
    assert_eq!(m.requests.borrow().len(), 1);
    let ids = (1..=101)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let lookup = feed::Plan::parse(&format!("tweet_id\n{ids}"), Some(1)).unwrap();
    assert_eq!(lookup.batches.len(), 2);
    assert_eq!(lookup.batches[0].keys.len(), 100);
}
#[test]
fn read_examples() {
    for name in ["following", "digest"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("examples/{name}.csv"));
        let plan = feed::Plan::read(&path, None).unwrap();
        assert!(plan.summary(&Temp::new().0).contains("24 giờ"));
    }
}
#[test]
fn twitter_text_v3_length() {
    assert_eq!(limit(), 280);
    assert_eq!(weight("abc中"), 5);
    assert_eq!(weight("a https://example.org/long/path. b"), 28);
    assert_eq!(weight("🇻🇳"), 2);
    assert_eq!(weight("🧑🏽‍💻"), 2);
    assert_eq!(weight("👩‍👩‍👧‍👦"), 2);
    let mut s = story();
    let budget = limit() - weight(&s.post.compose(""));
    s.drafts[1] = "a".repeat(budget);
    assert_eq!(weight(&preview(&s, Channel::X).unwrap()), limit());
    s.drafts[1].push('a');
    assert!(preview(&s, Channel::X).is_err());
}
