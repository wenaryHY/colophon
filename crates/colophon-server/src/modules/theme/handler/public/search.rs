use std::sync::Arc;

use axum::{
    Extension,
    extract::{Query, State},
    http::HeaderMap,
    response::Response,
};
use serde::Deserialize;

use super::{
    build_request_template_env, render_404_page, render_template_html, resolve_effective_site_url,
    select_template_or_index,
};
use crate::{
    modules::theme::context::TemplateContext,
    shared::error::{AppError, AppResult},
    state::AppState,
};

/// 搜索页查询参数
#[derive(Debug, Deserialize)]
pub struct SearchPageQuery {
    #[serde(default)]
    pub keyword: String,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub page_size: Option<i64>,
}

impl SearchPageQuery {
    #[must_use]
    pub fn pagination(&self) -> crate::shared::pagination::PaginationQuery {
        crate::shared::pagination::PaginationQuery {
            page: self.page,
            page_size: self.page_size,
        }
    }
}

/// `搜索页：/search?keyword=xxx&page=1&page_size=20`
pub async fn render_search(
    State(state): State<Arc<AppState>>,
    Extension(csp_nonce): Extension<crate::shared::security::CspNonce>,
    headers: HeaderMap,
    auth: Option<crate::shared::auth::AuthUser>,
    Query(query): Query<SearchPageQuery>,
) -> AppResult<Response> {
    let client_request_id =
        crate::shared::request_id::extract_or_generate_client_request_id(&headers);
    tracing::info!(
        module = "theme",
        event = "render_search",
        client_request_id = %client_request_id,
        keyword = ?query.keyword,
        authenticated = auth.is_some(),
        "rendering search page"
    );

    let keyword = query.keyword.trim().to_string();
    let (page_i64, page_size_i64, offset) = query.pagination().normalized(20, 100);
    let page = u32::try_from(page_i64.max(1)).unwrap_or(u32::MAX);
    let page_size = u32::try_from(page_size_i64.max(1)).unwrap_or(u32::MAX);

    let (posts, total) = if keyword.is_empty() {
        (Vec::new(), 0i64)
    } else {
        let posts = crate::modules::post::repository::search_posts(
            &state.pool,
            &keyword,
            None,
            None,
            page_size_i64,
            offset,
        )
        .await
        .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {e}")))?;
        let total =
            crate::modules::post::repository::count_search_posts(&state.pool, &keyword, None, None)
                .await
                .map_err(|e| AppError::Anyhow(anyhow::anyhow!("Database error: {e}")))?;
        (posts, total)
    };

    let total_u32 = u32::try_from(total.max(0)).unwrap_or(u32::MAX);
    let total_pages = super::calculate_total_pages(total, page_size);

    let ctx = match TemplateContext::load(&state).await {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(
                module = "theme",
                event = "search_template_context_load_failed",
                error = %e,
                "failed to load template context, falling back to 404"
            );
            return Ok(render_404_page(&state, &headers, &csp_nonce.0).await);
        }
    };

    let mut fallback = String::new();
    let effective_site_url = resolve_effective_site_url(&ctx, &headers, &mut fallback);

    let page_title = if keyword.is_empty() {
        format!("搜索 - {}", ctx.site_title)
    } else {
        format!("搜索: {} - {}", keyword, ctx.site_title)
    };
    let seo_description = if keyword.is_empty() {
        format!("在 {} 中搜索文章", ctx.site_title)
    } else {
        format!("搜索「{keyword}」的结果，共 {total} 篇")
    };
    let seo_meta = crate::modules::seo::meta::build_home_meta(
        &page_title,
        &seo_description,
        effective_site_url,
        "",
        "",
    );
    let json_ld = crate::modules::seo::meta::build_home_json_ld(
        &page_title,
        &seo_description,
        effective_site_url,
    );

    let env = build_request_template_env(&state, &ctx, &headers, &csp_nonce.0).await?;
    let template_name = select_template_or_index(&env, "search.html", "search_template_not_found");

    render_template_html(
        &env,
        template_name,
        minijinja::context! {
            keyword => keyword,
            posts => posts,
            page => page,
            page_size => page_size,
            total => total_u32,
            total_pages => total_pages,
            seo_meta => seo_meta,
            json_ld => json_ld,
            current_user => auth,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_page_query_parses_keyword_and_pagination() {
        let q: SearchPageQuery =
            serde_urlencoded::from_str("keyword=rust&page=1&page_size=20").unwrap();
        assert_eq!(q.keyword, "rust");
        assert_eq!(q.page, Some(1));
        assert_eq!(q.page_size, Some(20));
    }

    #[test]
    fn search_page_query_defaults_when_empty() {
        let q: SearchPageQuery = serde_urlencoded::from_str("").unwrap();
        assert_eq!(q.keyword, "");
        assert_eq!(q.page, None);
        assert_eq!(q.page_size, None);
    }

    #[test]
    fn search_page_query_pagination_method_returns_correct_values() {
        let q: SearchPageQuery =
            serde_urlencoded::from_str("keyword=test&page=2&page_size=15").unwrap();
        let p = q.pagination();
        assert_eq!(p.page, Some(2));
        assert_eq!(p.page_size, Some(15));
    }

    #[test]
    fn search_page_query_does_not_use_serde_flatten() {
        let q: SearchPageQuery =
            serde_urlencoded::from_str("keyword=test&page=1&page_size=10").unwrap();
        assert_eq!(q.page, Some(1));
        assert_eq!(q.page_size, Some(10));
    }
}
