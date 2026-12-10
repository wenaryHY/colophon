use slug::slugify;

#[must_use]
pub fn generate_slug(name: &str, custom: Option<&str>) -> String {
    custom
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| slugify(name), std::string::ToString::to_string)
}
// bench
