//! Length policy from twitter/twitter-text v3 (Apache-2.0).
//! Local estimate, not the full upstream tokenizer.
use crate::platform::nfc;
use std::sync::LazyLock;

struct Policy {
    maximum: usize,
    url: usize,
    default: usize,
    ranges: Vec<(std::ops::RangeInclusive<u32>, usize)>,
    emoji: bool,
}
static POLICY: LazyLock<Policy> = LazyLock::new(|| {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("../third_party/twitter-text/v3.json"))
            .expect("embedded twitter-text policy");
    let scale = v["scale"].as_u64().unwrap();
    let units = |weight: &serde_json::Value| (weight.as_u64().unwrap() / scale) as usize;
    let ranges = v["ranges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let start = r["start"].as_u64().unwrap() as u32;
            let end = r["end"].as_u64().unwrap() as u32;
            (start..=end, units(&r["weight"]))
        })
        .collect();
    Policy {
        maximum: v["maxWeightedTweetLength"].as_u64().unwrap() as usize,
        url: v["transformedURLLength"].as_u64().unwrap() as usize,
        default: units(&v["defaultWeight"]),
        ranges,
        emoji: v["emojiParsingEnabled"] == true,
    }
});
pub fn limit() -> usize {
    POLICY.maximum
}
fn codepoint(c: char) -> usize {
    POLICY
        .ranges
        .iter()
        .find_map(|(range, w)| range.contains(&(c as u32)).then_some(*w))
        .unwrap_or(POLICY.default)
}

fn pictograph(c: char) -> bool {
    matches!(c as u32,0x1f300..=0x1faff|0x2600..=0x27bf)
}
fn plain(s: &str) -> usize {
    let mut total = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if POLICY.emoji && pictograph(c) {
            // Fold common emoji variations, skin tones and joined pictographs.
            loop {
                chars.next_if_eq(&'\u{fe0f}');
                chars.next_if(|ch| matches!(*ch as u32, 0x1f3fb..=0x1f3ff));
                let mut probe = chars.clone();
                if probe.next() == Some('\u{200d}') && probe.next().is_some_and(pictograph) {
                    chars = probe;
                } else {
                    break;
                }
            }
            total += POLICY.default;
        } else if POLICY.emoji
            && matches!(c as u32, 0x1f1e6..=0x1f1ff)
            && chars
                .next_if(|ch| matches!(*ch as u32, 0x1f1e6..=0x1f1ff))
                .is_some()
        {
            total += POLICY.default;
        } else {
            total += codepoint(c)
        }
    }
    total
}

pub fn weight(text: &str) -> usize {
    nfc(text)
        .split_inclusive(char::is_whitespace)
        .map(|part| {
            let left = part.trim_start_matches(['(', '[', '<', '"']);
            let link = left.trim_end();
            let link = link.trim_end_matches([',', '.', '!', ';', ':', ')', ']', '>', '"', '?']);
            let host = link
                .strip_prefix("https://")
                .or_else(|| link.strip_prefix("http://"))
                .unwrap_or("")
                .split('/')
                .next()
                .unwrap_or("");
            if host.contains('.') && !host.starts_with('.') && !host.ends_with('.') {
                plain(&part[..part.len() - left.len()]) + POLICY.url + plain(&left[link.len()..])
            } else {
                plain(part)
            }
        })
        .sum()
}
