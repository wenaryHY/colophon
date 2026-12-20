use chrono::{DateTime, NaiveDateTime, Utc};

pub(crate) fn timestamp(raw: &str) -> Option<DateTime<Utc>> {
    NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S%.f")
        .map(|value| value.and_utc())
        .or_else(|_| DateTime::parse_from_rfc3339(raw).map(|value| value.to_utc()))
        .ok()
}

/// XML 1.0 text and double-quoted attributes. Discard illegal control characters.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\r' | '\n' => out.push(ch),
            '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {}
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_support_sqlite_and_explicit_offsets() {
        let date = timestamp("2026-12-10 16:00:00").unwrap();
        assert_eq!(Some(date), timestamp("2026-12-11T00:00:00+08:00"));
        assert_eq!(timestamp("bad date"), None);
    }

    #[test]
    fn xml_preserves_unicode_and_removes_forbidden_controls() {
        assert_eq!(
            escape("甲\u{1}\n<&>\"'乙\u{ffff}"),
            "甲\n&lt;&amp;&gt;&quot;&apos;乙"
        );
    }
}
