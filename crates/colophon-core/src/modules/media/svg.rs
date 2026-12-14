//! Rebuild a static SVG from a small, inert subset. No CSS, links, external
//! references, namespaces supplied by the uploader, animation, or HTML.
use crate::shared::error::{AppError, AppResult};
use quick_xml::{
    Reader,
    escape::escape,
    events::{BytesStart, Event},
};
use std::fmt::Write;

fn invalid() -> AppError {
    AppError::BadRequest("invalid or unsupported SVG".into())
}

fn allowed_element(name: &[u8]) -> bool {
    matches!(
        name,
        b"svg"
            | b"g"
            | b"path"
            | b"rect"
            | b"circle"
            | b"ellipse"
            | b"line"
            | b"polyline"
            | b"polygon"
            | b"title"
            | b"desc"
            | b"text"
            | b"tspan"
            | b"defs"
            | b"linearGradient"
            | b"radialGradient"
            | b"stop"
            | b"clipPath"
    )
}

fn allowed_attribute(key: &str, value: &str) -> bool {
    match key {
        "fill" | "stroke" | "stop-color" | "clip-path" => {
            let local = value
                .strip_prefix("url(#")
                .and_then(|v| v.strip_suffix(')'));
            local.is_some_and(|id| {
                id.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            }) || (value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"#,.%() -".contains(&b))
                && !value.to_ascii_lowercase().replace(' ', "").contains("url"))
        }
        "id"
        | "viewBox"
        | "preserveAspectRatio"
        | "width"
        | "height"
        | "x"
        | "y"
        | "x1"
        | "x2"
        | "y1"
        | "y2"
        | "cx"
        | "cy"
        | "r"
        | "rx"
        | "ry"
        | "fx"
        | "fy"
        | "points"
        | "d"
        | "transform"
        | "opacity"
        | "fill-opacity"
        | "stroke-opacity"
        | "stroke-width"
        | "stroke-linecap"
        | "stroke-linejoin"
        | "stroke-dasharray"
        | "fill-rule"
        | "clip-rule"
        | "offset"
        | "stop-opacity"
        | "gradientUnits"
        | "gradientTransform"
        | "font-size"
        | "text-anchor"
        | "shape-rendering" => value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" \t\r\n.,%()+-_".contains(&b)),
        _ => false,
    }
}

fn start(
    reader: &Reader<&[u8]>,
    tag: &BytesStart<'_>,
    out: &mut String,
    root: bool,
) -> AppResult<()> {
    let name = tag.name();
    let name = std::str::from_utf8(name.as_ref()).map_err(|_| invalid())?;
    let _ = write!(out, "<{name}");
    if root {
        out.push_str(r#" xmlns="http://www.w3.org/2000/svg""#);
    }
    for (index, attr) in tag.attributes().enumerate() {
        if index >= 128 {
            return Err(invalid());
        }
        let attr = attr.map_err(|_| invalid())?;
        let key = std::str::from_utf8(attr.key.as_ref()).map_err(|_| invalid())?;
        let value = attr
            .decode_and_unescape_value(reader.decoder())
            .map_err(|_| invalid())?;
        if allowed_attribute(key, &value) {
            let _ = write!(out, r#" {key}="{}""#, escape(value));
        }
    }
    Ok(())
}

pub(super) fn sanitize(data: &[u8]) -> AppResult<Vec<u8>> {
    let mut reader = Reader::from_str(std::str::from_utf8(data).map_err(|_| invalid())?);
    let mut out = String::new();
    let mut depth = 0usize;
    let mut skip = None;
    loop {
        let event = reader.read_event().map_err(|_| invalid())?;
        match &event {
            Event::Start(tag) | Event::Empty(tag) => {
                if depth == 0 && (!out.is_empty() || tag.name().as_ref() != b"svg") {
                    return Err(invalid());
                }
                if depth >= 128 {
                    return Err(invalid());
                }
                let empty = matches!(event, Event::Empty(_));
                if skip.is_none() {
                    if allowed_element(tag.name().as_ref()) {
                        start(&reader, tag, &mut out, depth == 0)?;
                        out.push_str(if empty { "/>" } else { ">" });
                    } else if !empty {
                        skip = Some(depth);
                    }
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(tag) => {
                depth = depth.checked_sub(1).ok_or_else(invalid)?;
                if skip.is_none() {
                    let _ = write!(
                        out,
                        "</{}>",
                        std::str::from_utf8(tag.name().as_ref()).map_err(|_| invalid())?
                    );
                } else if skip == Some(depth) {
                    skip = None;
                }
            }
            Event::Text(text) if skip.is_none() => {
                let value = text.decode().map_err(|_| invalid())?;
                if depth > 0 {
                    out.push_str(&escape(value));
                } else if !value.trim().is_empty() {
                    return Err(invalid());
                }
            }
            Event::GeneralRef(reference) if depth > 0 && skip.is_none() => {
                let entity = reference.decode().map_err(|_| invalid())?;
                let encoded = format!("&{entity};");
                let decoded = quick_xml::escape::unescape(&encoded).map_err(|_| invalid())?;
                out.push_str(&escape(decoded));
            }
            Event::DocType(_) => return Err(invalid()),
            Event::Eof => break,
            _ => {}
        }
    }
    if depth != 0 || out.is_empty() {
        return Err(invalid());
    }
    Ok(out.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn static_shapes_survive_but_executable_content_does_not() {
        let raw=br##"<svg onLoad="bad"><script>bad</script><foreignObject><text>bad</text></foreignObject><path fill="url(https://bad)" d="M0 0" onclick="bad"/><image href="javascript:bad"/><rect fill="#abc"/><title>A &amp; B</title></svg>"##;
        let clean = String::from_utf8(sanitize(raw).unwrap()).unwrap();
        assert!(!clean.contains("bad"));
        assert!(clean.contains("M0 0") && clean.contains("#abc") && clean.contains("A &amp; B"));
        assert_eq!(sanitize(clean.as_bytes()).unwrap(), clean.as_bytes());
    }
    #[test]
    fn reject_invalid_roots_and_entities() {
        for doc in [
            "<html/>",
            "<svg/><svg/>",
            "<svg>",
            "<!DOCTYPE svg><svg/>",
            "<svg><g></svg>",
        ] {
            assert!(sanitize(doc.as_bytes()).is_err());
        }
    }
}
