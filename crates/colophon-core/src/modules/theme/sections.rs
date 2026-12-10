pub mod layout;

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn validates_block_properties_using_the_embedded_schema() {
        let themes = tempfile::tempdir().unwrap();
        let schema = load_section_schema(themes.path(), "default").await.unwrap();
        let mut block: SectionBlock = serde_json::from_value(serde_json::json!({
            "type": "cta",
            "props": { "heading": "Read more", "label": "Blog", "url": "/posts" }
        }))
        .unwrap();
        assert!(validate_sections(std::slice::from_ref(&block), &schema).is_ok());
        block
            .props
            .insert("url".into(), serde_json::json!("javascript:alert(0)"));
        assert!(validate_sections(std::slice::from_ref(&block), &schema).is_err());
        block.kind = "../cta".into();
        assert!(validate_sections(&[block], &schema).is_err());
    }
}
use std::{collections::BTreeMap, path::Path};

use minijinja::{Environment, ErrorKind, context};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use crate::{
    embedded::EmbeddedDefaultTheme,
    shared::error::{AppError, AppResult},
};

const MAX_SECTIONS: usize = 24;
const MAX_TEXT_BYTES: usize = 4000;

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct SectionBlock {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub props: BTreeMap<String, Value>,
}

pub type SectionSchema = BTreeMap<String, SectionDefinition>;

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct SectionDefinition {
    pub label: String,
    pub fields: BTreeMap<String, SectionField>,
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct SectionField {
    pub label: String,
    #[serde(rename = "type")]
    pub kind: SectionFieldKind,
    #[serde(default)]
    pub required: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SectionFieldKind {
    Text,
    Url,
    PostLimit,
    TextList,
}

fn valid_identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}

/// Loads field definitions from the active theme, with the embedded default as a fallback.
pub async fn load_section_schema(theme_dir: &Path, slug: &str) -> AppResult<SectionSchema> {
    if !valid_identifier(slug) {
        return Err(AppError::BadRequest("Invalid theme name".into()));
    }
    let schema_path = theme_dir.join(slug).join("sections/schema.toml");
    let source = match tokio::fs::read_to_string(schema_path).await {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && slug == "default" => {
            let Some(asset) = EmbeddedDefaultTheme::get("sections/schema.toml") else {
                return Ok(SectionSchema::new());
            };
            String::from_utf8(asset.data.into_owned())
                .map_err(|error| AppError::Anyhow(error.into()))?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(SectionSchema::new());
        }
        Err(error) => return Err(error.into()),
    };
    let schema: SectionSchema =
        toml::from_str(&source).map_err(|error| AppError::Anyhow(error.into()))?;
    if schema.keys().any(|kind| !valid_identifier(kind)) {
        return Err(AppError::BadRequest(
            "Invalid section type in theme schema".into(),
        ));
    }
    Ok(schema)
}

fn valid_text(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| text.len() <= MAX_TEXT_BYTES)
}

fn valid_url(value: &Value) -> bool {
    let Some(text) = value.as_str() else {
        return false;
    };
    if text.len() > MAX_TEXT_BYTES || text.contains(['\\', ' ', '\r', '\n', '\t']) {
        return false;
    }
    if text.starts_with('/') && !text.starts_with("//") {
        return true;
    }
    url::Url::parse(text)
        .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
}

impl SectionFieldKind {
    fn accepts(self, value: &Value) -> bool {
        match self {
            Self::Text => valid_text(value),
            Self::Url => valid_url(value),
            Self::PostLimit => value
                .as_u64()
                .is_some_and(|count| (1..=20).contains(&count)),
            Self::TextList => value
                .as_array()
                .is_some_and(|items| items.len() <= 12 && items.iter().all(valid_text)),
        }
    }
}

fn validate_section(block: &SectionBlock, schema: &SectionSchema) -> AppResult<()> {
    let definition = schema
        .get(&block.kind)
        .filter(|_| valid_identifier(&block.kind))
        .ok_or_else(|| AppError::BadRequest(format!("Unknown section type: {}", block.kind)))?;
    for (name, value) in &block.props {
        if !definition
            .fields
            .get(name)
            .is_some_and(|field| field.kind.accepts(value))
        {
            return Err(AppError::BadRequest(format!(
                "Invalid section field: {name}"
            )));
        }
    }
    for (name, field) in &definition.fields {
        if field.required && !block.props.contains_key(name) {
            return Err(AppError::BadRequest(format!(
                "Missing section field: {name}"
            )));
        }
    }
    Ok(())
}

/// Validates an ordered layout against the active theme before saving or previewing.
pub fn validate_sections(blocks: &[SectionBlock], schema: &SectionSchema) -> AppResult<()> {
    if blocks.len() > MAX_SECTIONS {
        return Err(AppError::BadRequest(format!(
            "At most {MAX_SECTIONS} sections are allowed"
        )));
    }
    for block in blocks {
        validate_section(block, schema)?;
    }
    Ok(())
}

/// Renders the sections supported by the current theme in their stored order.
pub fn render_sections(
    env: &Environment<'_>,
    blocks: &[SectionBlock],
    schema: &SectionSchema,
) -> AppResult<String> {
    let mut html = String::new();
    for block in blocks.iter().take(MAX_SECTIONS) {
        if validate_section(block, schema).is_err() {
            continue;
        }
        let name = format!("sections/{}.html", block.kind);
        let template = match env.get_template(&name) {
            Ok(template) => template,
            Err(error) if error.kind() == ErrorKind::TemplateNotFound => continue,
            Err(error) => return Err(AppError::Anyhow(error.into())),
        };
        html.push_str(
            &template
                .render(context!(section => block.props))
                .map_err(|error| AppError::Anyhow(error.into()))?,
        );
    }
    Ok(html)
}
