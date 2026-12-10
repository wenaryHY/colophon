use serde::Deserialize;

use crate::shared::pagination::PaginationQuery;

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct MediaQuery {
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub page_size: Option<i64>,
    pub kind: Option<String>,
    pub keyword: Option<String>,
    pub category: Option<String>,
}

impl MediaQuery {
    #[must_use]
    pub fn pagination(&self) -> PaginationQuery {
        PaginationQuery {
            page: self.page,
            page_size: self.page_size,
        }
    }
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct RenameMediaRequest {
    pub name: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct UpdateCategoryRequest {
    pub category: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CreateMediaCategoryRequest {
    pub name: String,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct UpdateMediaCategoryCrudRequest {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_query_parses_all_fields() {
        let q: MediaQuery = serde_urlencoded::from_str(
            "page=1&page_size=20&kind=image&keyword=logo&category=avatars",
        )
        .unwrap();
        assert_eq!(q.page, Some(1));
        assert_eq!(q.page_size, Some(20));
        assert_eq!(q.kind.as_deref(), Some("image"));
        assert_eq!(q.keyword.as_deref(), Some("logo"));
        assert_eq!(q.category.as_deref(), Some("avatars"));
    }

    #[test]
    fn media_query_defaults_when_empty() {
        let q: MediaQuery = serde_urlencoded::from_str("").unwrap();
        assert_eq!(q.page, None);
        assert_eq!(q.page_size, None);
        assert_eq!(q.kind, None);
        assert_eq!(q.keyword, None);
        assert_eq!(q.category, None);
    }

    #[test]
    fn media_query_pagination_method_returns_correct_values() {
        let q: MediaQuery = serde_urlencoded::from_str("page=3&page_size=50&kind=video").unwrap();
        let p = q.pagination();
        assert_eq!(p.page, Some(3));
        assert_eq!(p.page_size, Some(50));
    }

    /// 回归测试：确保 MediaQuery 不使用 #[serde(flatten)]。
    #[test]
    fn media_query_does_not_use_serde_flatten() {
        let q: MediaQuery = serde_urlencoded::from_str("page=1&page_size=20").unwrap();
        assert_eq!(q.page, Some(1));
        assert_eq!(q.page_size, Some(20));
    }
}
