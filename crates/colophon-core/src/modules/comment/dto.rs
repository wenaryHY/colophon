use serde::Deserialize;

use crate::shared::pagination::PaginationQuery;

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CreateCommentRequest {
    pub content: String,
    pub parent_id: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct CommentQuery {
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub page_size: Option<i64>,
    pub status: Option<String>,
}

impl CommentQuery {
    #[must_use]
    pub fn pagination(&self) -> PaginationQuery {
        PaginationQuery {
            page: self.page,
            page_size: self.page_size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comment_query_parses_page_and_status() {
        let q: CommentQuery =
            serde_urlencoded::from_str("page=1&page_size=6&status=approved").unwrap();
        assert_eq!(q.page, Some(1));
        assert_eq!(q.page_size, Some(6));
        assert_eq!(q.status.as_deref(), Some("approved"));
    }

    #[test]
    fn comment_query_defaults_when_empty() {
        let q: CommentQuery = serde_urlencoded::from_str("").unwrap();
        assert_eq!(q.page, None);
        assert_eq!(q.page_size, None);
        assert_eq!(q.status, None);
    }

    #[test]
    fn comment_query_pagination_method_returns_correct_values() {
        let q: CommentQuery =
            serde_urlencoded::from_str("page=2&page_size=20&status=pending").unwrap();
        let p = q.pagination();
        assert_eq!(p.page, Some(2));
        assert_eq!(p.page_size, Some(20));
    }

    /// 回归测试：确保 CommentQuery 不使用 #[serde(flatten)]。
    #[test]
    fn comment_query_does_not_use_serde_flatten() {
        let q: CommentQuery = serde_urlencoded::from_str("page=1&page_size=6").unwrap();
        assert_eq!(q.page, Some(1));
        assert_eq!(q.page_size, Some(6));
    }
}
