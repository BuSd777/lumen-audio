//! Pure LRC parser. Word timing exists only when explicitly present and coherent.
use super::{Line, Lyrics, Word};
fn word_stamp(tag: &str) -> Option<i64> {
    let (minutes, seconds) = tag.split_once(':')?;
    if minutes.is_empty() || !minutes.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let minutes = minutes.parse::<u32>().ok()?;
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    if whole.len() != 2
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > 3
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let seconds = whole.parse::<u32>().ok()?;
    if minutes > 10000 || seconds >= 60 {
        return None;
    }
    let millis = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<i64>().ok()? * 10_i64.pow(3 - fraction.len() as u32)
    };
    Some(i64::from(minutes) * 60000 + i64::from(seconds) * 1000 + millis)
}
fn enhanced_words(mut rest: &str, line_at: i64) -> (String, Vec<Word>) {
    let mut text = String::new();
    let mut words = Vec::new();
    let mut stamp = None;
    let mut valid = true;
    let mut previous = line_at;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open + 1..].find('>') else {
            valid = false;
            break;
        };
        let part = &rest[..open];
        text.push_str(part);
        if !part.is_empty() {
            if let Some(at_ms) = stamp {
                words.push(Word {
                    at_ms,
                    text: part.into(),
                });
            } else if !part.trim().is_empty() {
                valid = false;
            }
        }
        let tag = &rest[open + 1..open + 1 + close];
        match word_stamp(tag) {
            Some(at) => {
                if at < previous {
                    valid = false;
                }
                previous = at;
                stamp = Some(at);
            }
            None => {
                valid = false;
                text.push_str(&rest[open..open + close + 2]);
            }
        }
        rest = &rest[open + close + 2..];
    }
    text.push_str(rest);
    if !rest.is_empty()
        && let Some(at_ms) = stamp
    {
        words.push(Word {
            at_ms,
            text: rest.into(),
        });
    }
    if !valid {
        words.clear();
    }
    (text, words)
}
pub fn parse_lrc(text: &str) -> Lyrics {
    let mut lines = vec![];
    let mut offset = 0;
    let mut plain = vec![];
    for line in text.trim_start_matches('\u{feff}').lines() {
        let mut rest = line.trim();
        let mut stamps = vec![];
        while let Some(s) = rest.strip_prefix('[') {
            let Some((tag, remaining)) = s.split_once(']') else {
                break;
            };
            if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.parse::<i64>().unwrap_or(0).clamp(-3_600_000, 3_600_000);
            } else if let Some(at) = word_stamp(tag) {
                stamps.push(at);
            }
            rest = remaining;
        }
        if stamps.is_empty() {
            if !rest.is_empty() {
                plain.push(rest);
            }
        } else {
            for at_ms in stamps {
                let (text, words) = enhanced_words(rest, at_ms);
                lines.push(Line { at_ms, text, words });
            }
        }
    }
    for l in &mut lines {
        l.at_ms = (l.at_ms + offset).max(0);
        for word in &mut l.words {
            word.at_ms = (word.at_ms + offset).max(0);
        }
    }
    lines.sort_by_key(|l| l.at_ms);
    for i in 0..lines.len().saturating_sub(1) {
        let next = lines[i + 1].at_ms;
        if next > lines[i].at_ms && lines[i].words.iter().any(|w| w.at_ms >= next) {
            lines[i].words.clear();
        }
    }
    let synchronized = !lines.is_empty();
    Lyrics {
        source: String::new(),
        plain: if synchronized {
            lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            plain.join("\n")
        },
        lines,
        synchronized,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enhanced_explicit_times_offsets_and_cyrillic_are_kept() {
        let l = parse_lrc(
            "[offset:-100]\n[00:01.00]<00:01.00>Тихий <00:01.60>свет<00:02.00>\n[00:03.00]Line two",
        );
        assert_eq!(l.lines[0].text, "Тихий свет");
        assert_eq!(
            l.lines[0].words.iter().map(|w| w.at_ms).collect::<Vec<_>>(),
            vec![900, 1500]
        );
        assert!(l.lines[1].words.is_empty());
    }
    #[test]
    fn invalid_or_missing_word_timing_falls_back_without_invention() {
        for raw in [
            "[00:01.00]prefix <00:01.50>word",
            "[00:01.00]<00:01.60>later <00:01.20>earlier",
            "[00:01.00]<00:01.00>text <oops>literal",
            "[00:01.00]plain words",
        ] {
            let l = parse_lrc(raw);
            assert!(l.synchronized);
            assert!(l.lines[0].words.is_empty(), "{raw}");
            assert!(!l.lines[0].text.is_empty());
        }
        assert_eq!(
            parse_lrc("[00:01.00]<oops>literal").lines[0].text,
            "<oops>literal"
        );
    }
    #[test]
    fn repeated_line_stamps_do_not_fabricate_shifted_word_times() {
        let l = parse_lrc("[00:01.00][00:04.00]<00:01.10>Test <00:01.60>line");
        assert_eq!(l.lines[0].words.len(), 2);
        assert!(l.lines[1].words.is_empty());
        assert_eq!(l.lines[1].text, "Test line");
    }
    #[test]
    fn boundary_invalid_tags_and_plain_fallback() {
        let l = parse_lrc("[00:01.00]<00:01.10>One <00:03.00>late\n[00:02.00]Next");
        assert!(l.lines[0].words.is_empty());
        assert!(!parse_lrc("[99:99]bad\nplain").synchronized);
        assert!(word_stamp("00:1e1").is_none());
        assert!(word_stamp("00:99.00").is_none());
    }
}
