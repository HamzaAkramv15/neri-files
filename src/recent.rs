// Недавние файлы: ~/.local/share/recently-used.xbel (общий список freedesktop; его ведут GTK-программы,
// Firefox, LibreOffice и др.). Только чтение: Files сам в него ничего не пишет.

use crate::fsx::Entry;
use std::path::PathBuf;

/// метка вида «недавние» в `View::search`
pub const MARK: &str = "\u{1}recent";
/// не больше стольких записей
const MAX: usize = 300;

fn file() -> PathBuf {
    crate::paths::data_dir().join("recently-used.xbel")
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e <= 8) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        match ent {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => match ent.strip_prefix('#').and_then(|n| n.strip_prefix('x').map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32) {
                Some(c) => out.push(c),
                None => out.push_str(&rest[..=end]),
            },
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let j = tag[i..].find('"')?;
    Some(&tag[i..i + j])
}

/// «2026-12-09T10:20:30Z» → секунды Unix (UTC)
fn stamp(s: &str) -> i64 {
    let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
    if n.len() < 6 {
        return 0;
    }
    let (y, m, d) = (n[0], n[1], n[2]);
    // дни от 1970-01-01 (гражданский календарь)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    days * 86400 + n[3] * 3600 + n[4] * 60 + n[5]
}

/// (путь, когда) по тексту xbel; новые первыми, без повторов
pub fn parse(xml: &str) -> Vec<(PathBuf, i64)> {
    let mut v: Vec<(PathBuf, i64)> = vec![];
    for chunk in xml.split("<bookmark ").skip(1) {
        let tag = chunk.split('>').next().unwrap_or("");
        let tag = format!(" {tag}");
        let Some(href) = attr(&tag, "href") else { continue };
        let Some(path) = crate::icons::uri_path(&unescape(href)) else { continue };
        let t = ["visited", "modified", "added"].iter().filter_map(|k| attr(&tag, k)).map(stamp).max().unwrap_or(0);
        match v.iter_mut().find(|(p, _)| *p == path) {
            Some(old) => old.1 = old.1.max(t),
            None => v.push((path, t)),
        }
    }
    v.sort_by_key(|a| std::cmp::Reverse(a.1));
    v
}

/// записи для окна: только то, что ещё есть на диске
pub fn list() -> Vec<Entry> {
    let Ok(xml) = std::fs::read_to_string(file()) else { return vec![] };
    let mut out = vec![];
    for (p, t) in parse(&xml) {
        if out.len() >= MAX {
            break;
        }
        // без `exists`: файл на отключённой сети не должен вешать окно, а пропавший просто не откроется — его и не показываем
        if let Some(mut e) = Entry::from_path(&p) {
            e.deleted = t;
            e.place = p.parent().map(|d| d.to_path_buf());
            out.push(e);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_newest_first_without_repeats_and_decodes_names() {
        let xml = r#"<?xml version="1.0"?><xbel version="1.0">
<bookmark href="file:///home/u/a%20b.txt" added="2026-12-01T10:00:00Z" modified="2026-12-01T10:00:00Z" visited="2026-12-01T10:00:00Z"><info/></bookmark>
<bookmark href="file:///home/u/Tom&amp;Jerry.png" added="2026-12-05T10:00:00Z" modified="2026-12-05T10:00:00Z" visited="2026-12-05T10:00:00Z"></bookmark>
<bookmark href="file:///home/u/a%20b.txt" added="2026-12-09T10:00:00Z" modified="2026-12-09T10:00:00Z" visited="2026-12-09T10:00:00Z"></bookmark>
<bookmark href="smb://nas/x" modified="2026-12-10T10:00:00Z"></bookmark>
</xbel>"#;
        let v = parse(xml);
        assert_eq!(v.len(), 2, "a network address is not a local file; a repeat is merged");
        assert_eq!(v[0].0, PathBuf::from("/home/u/a b.txt"));
        assert_eq!(v[1].0, PathBuf::from("/home/u/Tom&Jerry.png"));
        assert!(v[0].1 > v[1].1);
    }

    #[test]
    fn stamps_are_utc_seconds_and_garbage_is_zero() {
        assert_eq!(stamp("1970-01-01T00:00:00Z"), 0);
        assert_eq!(stamp("2000-03-01T00:00:01Z"), 951_868_801);
        assert_eq!(stamp("2026-12-09T10:20:30Z") - stamp("2026-12-09T10:20:29Z"), 1);
        assert_eq!(stamp(""), 0);
        assert_eq!(stamp("soon"), 0);
    }

    #[test]
    fn broken_input_gives_nothing_and_entities_decode() {
        assert!(parse("").is_empty());
        assert!(parse("<bookmark ").is_empty());
        assert!(parse("<bookmark href=\">").is_empty());
        assert_eq!(unescape("a&amp;b &lt;&#65;&#x42;&gt; &bogus; & &"), "a&b <AB> &bogus; & &");
    }
}
