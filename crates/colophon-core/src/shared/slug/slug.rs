use slug::slugify;

#[must_use]
pub fn generate_slug(name: &str, custom: Option<&str>) -> String {
    custom
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| slugify(name), std::string::ToString::to_string)
}

/// Keep the existing conversion for short titles and taxonomy slugs. The
/// uniqueness suffix, when needed, is added separately by the post service.
pub(crate) fn generate_post_slug(title: &str, custom: Option<&str>) -> String {
    const LIMIT: usize = 48;
    let mut slug = generate_slug(title, custom);
    if slug.len() <= LIMIT || custom.is_some_and(|s| !s.trim().is_empty()) {
        return slug;
    }
    let Some(first_han) = title.find(|ch| {
        matches!(ch, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
    }) else {
        return slug;
    };
    // slugify produces ASCII. Include a separator exactly at the limit.
    let end = slug[..=LIMIT].rfind('-').unwrap_or_else(|| {
        // A long Latin prefix can run straight into the first syllable.
        match slugify(&title[..first_han]).len() {
            0 => LIMIT,
            n => n.min(LIMIT),
        }
    });
    slug.truncate(end);
    slug
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_slug_keeps_complete_syllables() {
        let title = "求职APP数据深度分析让你的简历脱颖而出";
        let short = generate_post_slug(title, None);
        assert!((40..=48).contains(&short.len()), "{short}");
        assert!(slugify(title).starts_with(&format!("{short}-")));
        assert_eq!(
            generate_post_slug(&"中".repeat(12), Some(" ")),
            "zhong-zhong-zhong-zhong-zhong-zhong-zhong-zhong"
        );
    }

    #[test]
    fn post_slug_preserves_short_custom_and_non_chinese_values() {
        let long = "abcd".repeat(18);
        assert_eq!(generate_post_slug("中文", Some(&long)), long);
        assert_eq!(generate_post_slug(&long, None), long);
        assert!(!generate_post_slug(&format!("\u{323af}{long}"), None).is_empty());
        assert_eq!(generate_post_slug("中文 Rust", None), slugify("中文 Rust"));
        assert_eq!(
            generate_post_slug(&format!("{long}中文"), None),
            &long[..48]
        );
        assert_eq!(
            generate_post_slug(&format!("{}中文", &long[..46]), None),
            &long[..46]
        );
    }
}
