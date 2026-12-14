use serde::{Deserialize, Serialize};

use crate::{modules::tag::domain::Tag, shared::pagination::PaginationQuery};

use super::document::ArticleDocument;
use super::post_types::{ContentType, PostStatus, Visibility};

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct PostQuery {
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub page_size: Option<i64>,
    pub category_id: Option<String>,
    pub keyword: Option<String>,
    pub status: Option<PostStatus>,
    pub content_type: Option<ContentType>,
}

impl PostQuery {
    #[must_use]
    pub fn pagination(&self) -> PaginationQuery {
        PaginationQuery {
            page: self.page,
            page_size: self.page_size,
        }
    }
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct SearchQuery {
    pub keyword: String,
    pub category_id: Option<String>,
    pub tag_id: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub page_size: Option<i64>,
}

impl SearchQuery {
    #[must_use]
    pub fn pagination(&self) -> PaginationQuery {
        PaginationQuery {
            page: self.page,
            page_size: self.page_size,
        }
    }
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CreatePostRequest {
    pub title: String,
    pub slug: Option<String>,
    pub excerpt: Option<String>,
    pub content_md: Option<String>,
    pub content_document: Option<ArticleDocument>,
    pub cover_media_id: Option<String>,
    pub status: Option<PostStatus>,
    pub visibility: Option<Visibility>,
    pub category_id: Option<String>,
    pub tag_ids: Option<Vec<String>>,
    pub allow_comment: Option<bool>,
    pub pinned: Option<bool>,
    pub content_type: Option<ContentType>,
    pub custom_html_path: Option<String>,
    pub page_render_mode: Option<String>,
    pub content_html: Option<String>,
    pub scheduled_at: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct UpdatePostRequest {
    pub title: Option<String>,
    pub slug: Option<String>,
    pub excerpt: Option<String>,
    pub content_md: Option<String>,
    pub content_document: Option<ArticleDocument>,
    pub cover_media_id: Option<String>,
    pub status: Option<PostStatus>,
    pub visibility: Option<Visibility>,
    pub category_id: Option<String>,
    pub tag_ids: Option<Vec<String>>,
    pub allow_comment: Option<bool>,
    pub pinned: Option<bool>,
    pub content_type: Option<ContentType>,
    pub custom_html_path: Option<String>,
    pub page_render_mode: Option<String>,
    pub content_html: Option<String>,
    pub scheduled_at: Option<String>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PublicPostResponse {
    #[serde(flatten)]
    pub post: super::domain::PublicPostDetail,
    pub tags: Vec<Tag>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct AdminPostListItem {
    #[serde(flatten)]
    pub post: super::domain::AdminPostSummary,
    pub tags: Vec<Tag>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct AdminPostResponse {
    #[serde(flatten)]
    pub post: super::domain::AdminPost,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_html_source: Option<String>,
    pub tags: Vec<Tag>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_document: Option<ArticleDocument>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_query_parses_full_query_string() {
        // 真实 Dashboard 调用：/admin/posts?page=1&page_size=100&content_type=post
        let q: PostQuery =
            serde_urlencoded::from_str("page=1&page_size=100&content_type=post").unwrap();
        assert_eq!(q.page, Some(1));
        assert_eq!(q.page_size, Some(100));
        assert_eq!(q.content_type, Some(ContentType::Post));
        assert_eq!(q.keyword, None);
        assert_eq!(q.status, None);
    }

    #[test]
    fn post_query_parses_with_status_and_keyword() {
        let q: PostQuery = serde_urlencoded::from_str(
            "page=2&page_size=10&status=published&keyword=hello&content_type=page",
        )
        .unwrap();
        assert_eq!(q.page, Some(2));
        assert_eq!(q.page_size, Some(10));
        assert_eq!(q.status, Some(PostStatus::Published));
        assert_eq!(q.keyword.as_deref(), Some("hello"));
        assert_eq!(q.content_type, Some(ContentType::Page));
    }

    #[test]
    fn post_query_defaults_when_empty() {
        let q: PostQuery = serde_urlencoded::from_str("").unwrap();
        assert_eq!(q.page, None);
        assert_eq!(q.page_size, None);
        assert_eq!(q.keyword, None);
        assert_eq!(q.status, None);
        assert_eq!(q.content_type, None);
    }

    #[test]
    fn post_query_pagination_method_returns_correct_values() {
        let q: PostQuery =
            serde_urlencoded::from_str("page=3&page_size=50&content_type=post").unwrap();
        let p = q.pagination();
        assert_eq!(p.page, Some(3));
        assert_eq!(p.page_size, Some(50));
    }

    /// 回归测试：确保 PostQuery 不使用 #[serde(flatten)]。
    /// serde_urlencoded 不支持 flatten，加回 flatten 会导致此测试失败（反序列化报错）。
    #[test]
    fn post_query_does_not_use_serde_flatten() {
        // 这是核心回归测试：如果有人加回 #[serde(flatten)]，
        // serde_urlencoded::from_str 会返回 Err，unwrap 会 panic。
        let q: PostQuery = serde_urlencoded::from_str("page=1&page_size=10&keyword=test").unwrap();
        assert_eq!(q.page, Some(1));
        assert_eq!(q.page_size, Some(10));
    }

    #[test]
    fn search_query_parses_full_query_string() {
        let q: SearchQuery = serde_urlencoded::from_str(
            "keyword=rust&category_id=cat1&tag_id=tag1&page=1&page_size=10",
        )
        .unwrap();
        assert_eq!(q.keyword, "rust");
        assert_eq!(q.category_id.as_deref(), Some("cat1"));
        assert_eq!(q.tag_id.as_deref(), Some("tag1"));
        assert_eq!(q.page, Some(1));
        assert_eq!(q.page_size, Some(10));
    }

    #[test]
    fn search_query_requires_keyword() {
        // keyword 是必填字段，缺失应反序列化失败
        let result: Result<SearchQuery, _> = serde_urlencoded::from_str("page=1&page_size=10");
        assert!(result.is_err());
    }

    #[test]
    fn search_query_pagination_method_returns_correct_values() {
        let q: SearchQuery =
            serde_urlencoded::from_str("keyword=test&page=2&page_size=20").unwrap();
        let p = q.pagination();
        assert_eq!(p.page, Some(2));
        assert_eq!(p.page_size, Some(20));
    }
}
