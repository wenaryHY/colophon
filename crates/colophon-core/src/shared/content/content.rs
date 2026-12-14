use pulldown_cmark::{Options, Parser, html};

#[must_use]
pub fn markdown_to_html(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    let parser = Parser::new_ext(markdown, options);
    let mut html_out = String::new();
    html::push_html(&mut html_out, parser);
    sanitize_html(&html_out)
}

#[must_use]
pub fn sanitize_html(html: &str) -> String {
    let mut builder = ammonia::Builder::default();
    allow_video(&mut builder);
    builder.add_tags(&["span", "mark"]);
    builder.add_tag_attributes("span", &["style"]);
    builder.add_tag_attributes("mark", &["style"]);
    builder.clean(html).to_string()
}

pub(crate) fn allow_video(builder: &mut ammonia::Builder<'_>) {
    builder
        .add_tags(&["video", "source"])
        .add_tag_attributes(
            "video",
            &["src", "poster", "controls", "playsinline", "preload"],
        )
        .add_tag_attributes("source", &["src", "type"]);
}

#[test]
fn safe_video_markup() {
    let html = markdown_to_html(
        r#"<video controls playsinline poster="javascript:bad" onerror="bad"><source src="/uploads/demo.webm" type="video/webm"><source src="javascript:bad"></video>"#,
    );
    assert!(
        html.contains("<video controls")
            && html.contains("/uploads/demo.webm")
            && html.contains("video/webm")
    );
    assert!(!html.contains("bad") && !html.contains("onerror"));
}
