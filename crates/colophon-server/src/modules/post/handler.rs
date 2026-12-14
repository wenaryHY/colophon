use crate::shared::auth::scopes::Grant;
use axum::{Extension, http::HeaderMap};
use std::sync::Arc;

fn version(headers: &HeaderMap) -> AppResult<Option<i64>> {
    headers
        .get("if-match")
        .map(|v| {
            v.to_str()
                .ok()
                .and_then(|s| s.trim_matches('"').parse().ok())
                .ok_or_else(|| AppError::BadRequest("invalid If-Match".into()))
        })
        .transpose()
}

async fn authorize_update(
    state: &Arc<AppState>,
    grant: &Grant,
    id: &str,
    expected: Option<i64>,
    body: &super::dto::UpdatePostRequest,
) -> AppResult<()> {
    let current = service::get_admin_post(state.clone(), id).await?.post;
    if current.deleted_at.is_some()
        || !current.content_type.is_post()
        || current.scheduled_at.is_some()
        || body.scheduled_at.is_some()
        || body.content_type.is_some()
        || body.custom_html_path.is_some()
        || body.page_render_mode.is_some()
    {
        return Err(AppError::Forbidden);
    }
    let changes = body.title.is_some()
        || body.slug.is_some()
        || body.content_md.is_some()
        || body.content_document.is_some()
        || body.content_html.is_some()
        || body.excerpt.is_some()
        || body.cover_media_id.is_some()
        || body.tag_ids.is_some()
        || body.category_id.is_some()
        || body.visibility.is_some()
        || body.allow_comment.is_some()
        || body.pinned.is_some();
    let target = body.status.unwrap_or(current.status);
    if !matches!(target, PostStatus::Draft | PostStatus::Published)
        || !matches!(current.status, PostStatus::Draft | PostStatus::Published)
        || (changes && !grant.has("posts:write"))
        || ((current.status == PostStatus::Published || target == PostStatus::Published)
            && !grant.has("posts:publish"))
    {
        return Err(AppError::Forbidden);
    }
    if expected != Some(current.revision) {
        return Err(AppError::Conflict(
            "supply current revision in If-Match".into(),
        ));
    }
    Ok(())
}

use axum::{
    Json,
    extract::{Multipart, Path, Query, State},
    response::IntoResponse,
};

use crate::{
    modules::{seo, theme::context::TemplateContext},
    shared::{
        auth::AdminUser,
        error::{AppError, AppResult},
        response::{ApiResponse, PaginatedResponse},
    },
    state::AppState,
};

use super::{
    document::{ArticleDocument, render_for_storage},
    dto::{
        AdminPostListItem, AdminPostResponse, CreatePostRequest, PostQuery, PublicPostResponse,
        SearchQuery,
    },
    post_types::{ContentType, PostStatus, Visibility},
    service,
};

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct ArticlePreview {
    pub html: String,
}

#[utoipa::path(
    post, path = "/api/v1/admin/posts/document-preview", tag = "admin.posts",
    request_body = ArticleDocument,
    responses((status = 200, body = ApiResponse<ArticlePreview>)),
    security(("jwt" = []))
)]
pub async fn preview_document(
    _admin: AdminUser,
    Json(document): Json<ArticleDocument>,
) -> AppResult<Json<ApiResponse<ArticlePreview>>> {
    let (rendered, _) = render_for_storage(document).await?;
    Ok(Json(ApiResponse::success(ArticlePreview {
        html: rendered.html,
    })))
}

/// GET /api/v1/posts — 列出公开文章
///
/// 返回 `status=published` 且 `visibility=public` 的文章列表。
/// 按 `pinned DESC, published_at DESC` 排序（置顶文章在前）。
/// 无需认证。
///
/// # Query Parameters
/// - `keyword` (optional): 标题/内容关键词模糊匹配（SQL LIKE，非全文搜索）
///   - 注意：全文搜索请用 `/api/v1/search` 端点
/// - `page` (optional, default: 1): 页码，从 1 开始
/// - `page_size` (optional, default: 10, max: 100): 每页数量
///
/// # Response
/// 返回 `ApiResponse<PaginatedResponse<PublicPostSummary>>`，每个 item 包含：
/// - `id`: 文章 ID
/// - `title`: 标题
/// - `slug`: URL slug
/// - `excerpt`: 摘要
/// - `author_display_name`: 作者显示名
/// - `category_name`: 分类名
/// - `published_at`: 发布时间（ISO 8601）
///
/// # Example
/// ```bash
/// # 列出所有文章
/// curl "http://localhost:2000/api/v1/posts"
///
/// # 关键词过滤 + 分页
/// curl "http://localhost:2000/api/v1/posts?keyword=rust&page=2&page_size=20"
/// ```
#[utoipa::path(get,path="/api/v1/posts",params(("fields"=Option<String>,Query),("page"=Option<i64>,Query),("page_size"=Option<i64>,Query),("keyword"=Option<String>,Query)),responses((status=200,body=serde_json::Value),(status=304,description="Not modified")))]
pub async fn list_public_posts(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<PostQuery>,
    Query(projection): Query<super::headless::Projection>,
) -> AppResult<axum::response::Response> {
    let mut data = serde_json::json!(service::list_public_posts(state, query).await?);
    super::headless::project(&mut data, projection.fields.as_deref())?;
    Ok(super::headless::cached(data, &headers))
}

/// GET /api/v1/posts/:slug — 获取单篇公开文章详情
///
/// 根据 slug 获取文章完整内容（包含 HTML 渲染后的正文）。
/// 仅返回 `status=published` 且 `visibility=public` 的文章。
/// 无需认证。
///
/// # Path Parameters
/// - `slug`: 文章 URL slug（唯一标识符）
///
/// # Response
/// 返回 `ApiResponse<PublicPostResponse>`，包含：
/// - `post`: 文章完整信息（包括 `content_html` 渲染后的正文）
/// - `tags`: 文章关联的标签列表
///
/// # Errors
/// - 404: 文章不存在、未发布或非公开
///
/// # Example
/// ```bash
/// curl "http://localhost:2000/api/v1/posts/my-first-post"
/// ```
#[utoipa::path(get,path="/api/v1/posts/{slug}",params(("slug"=String,Path)),responses((status=200,body=ApiResponse<PublicPostResponse>),(status=304,description="Not modified")))]
pub async fn get_public_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> AppResult<axum::response::Response> {
    Ok(super::headless::cached(
        serde_json::json!(service::get_public_post(state, &slug).await?),
        &headers,
    ))
}

/// GET /api/v1/search — 全文搜索公开文章
///
/// 基于 `SQLite` FTS5 的全文检索，支持中英文。
/// 仅搜索 `status=published` 且 `visibility=public` 的文章。
/// 无需认证。
///
/// # Query Parameters
/// - `keyword` (required): 搜索关键词，必填
/// - `category_id` (optional): 按分类 ID 过滤
/// - `tag_id` (optional): 按标签 ID 过滤
/// - `page` (optional, default: 1): 页码，从 1 开始
/// - `page_size` (optional, default: 10, max: 100): 每页数量
///
/// # Response
/// ```json
/// {
///   "code": 0,
///   "message": "ok",
///   "data": {
///     "items": [
///       {
///         "id": "...",
///         "title": "...",
///         "slug": "...",
///         "excerpt": "...",
///         "author_display_name": "...",
///         "category_name": "...",
///         "published_at": "2024-01-01T12:00:00Z"
///       }
///     ],
///     "pagination": {
///       "page": 1,
///       "page_size": 10,
///       "total": 42
///     }
///   },
///   "request_id": "..."
/// }
/// ```
///
/// # Example
/// ```bash
/// curl "http://localhost:2000/api/v1/search?keyword=rust&page=1&page_size=20"
/// curl "http://localhost:2000/api/v1/search?keyword=性能优化&category_id=tech"
/// ```
pub async fn search_posts(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> AppResult<Json<ApiResponse<PaginatedResponse<super::domain::PublicPostSummary>>>> {
    Ok(Json(ApiResponse::success(
        service::search_posts(state, query).await?,
    )))
}

/// GET /api/v1/admin/posts — 列出后台文章（管理员）
///
/// 返回所有状态的文章（包括草稿、已发布、私有），用于后台管理。
/// 需要 Admin 权限（通过 `AdminUser` 提取器验证）。
///
/// # Query Parameters
/// - `keyword` (optional): 标题/内容关键词模糊匹配
/// - `status` (optional): 按状态过滤（`draft` | `published`）
/// - `content_type` (optional): 按类型过滤（`post` | `page`）
/// - `page` (optional, default: 1): 页码
/// - `page_size` (optional, default: 10, max: 100): 每页数量
///
/// # Response
/// 返回 `ApiResponse<PaginatedResponse<AdminPostListItem>>`，每个 item 包含：
/// - `post`: 文章摘要和管理字段，正文请从文章详情接口获取
/// - `tags`: 关联标签列表
///
/// # Authentication
/// 需要携带有效的 session cookie（Admin 角色）。
///
/// # Example
/// ```bash
/// # 列出所有草稿
/// curl -b cookies.txt "http://localhost:2000/api/v1/admin/posts?status=draft"
///
/// # 列出所有页面类型
/// curl -b cookies.txt "http://localhost:2000/api/v1/admin/posts?content_type=page"
/// ```
#[utoipa::path(
    get,
    path = "/api/v1/admin/posts",
    tag = "admin.posts",
    params(PostQuery),
    responses(
        (status = 200, description = "文章列表", body = ApiResponse<PaginatedResponse<AdminPostListItem>>),
        (status = 401, description = "未认证"),
        (status = 403, description = "无管理员权限"),
    ),
    security(("jwt" = []))
)]
pub async fn list_admin_posts(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Query(query): Query<PostQuery>,
) -> AppResult<Json<ApiResponse<PaginatedResponse<AdminPostListItem>>>> {
    Ok(Json(ApiResponse::success(
        service::list_admin_posts(state, query).await?,
    )))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/posts/{id}",
    tag = "admin.posts",
    params(("id" = String, Path, description = "文章 ID")),
    responses((status = 200, description = "文章详情", body = ApiResponse<AdminPostResponse>)),
    security(("jwt" = []))
)]
pub async fn get_admin_post(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> AppResult<Json<ApiResponse<AdminPostResponse>>> {
    let mut detail = service::get_admin_post(state.clone(), &id).await?;
    if let Some(folder) = detail
        .post
        .custom_html_path
        .as_deref()
        .and_then(|path| path.strip_prefix("pages/"))
        && !folder.is_empty()
        && folder
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '-' || ch == '_')
    {
        let path = state
            .upload_dir
            .join("pages")
            .join(folder)
            .join("index.html");
        if tokio::fs::metadata(&path)
            .await
            .is_ok_and(|meta| meta.is_file() && meta.len() <= 2_000_000)
        {
            detail.custom_html_source = tokio::fs::read_to_string(path).await.ok();
        }
    }
    Ok(Json(ApiResponse::success(detail)))
}

/// POST /api/v1/admin/posts — 创建新文章（管理员）
///
/// 创建新文章或页面。需要 Admin 权限。
///
/// # Request Body
/// `CreatePostRequest` JSON 对象：
/// - `title` (required): 文章标题
/// - `slug` (optional): URL slug，留空自动生成
/// - `excerpt` (optional): 摘要
/// - `content_md` (optional): Markdown 原文
/// - `cover_media_id` (optional): 封面图 media ID
/// - `status` (optional, default: draft): 状态（`draft` | `published`）
/// - `visibility` (optional, default: public): 可见性（`public` | `private`）
/// - `category_id` (optional): 分类 ID
/// - `tag_ids` (optional): 标签 ID 数组
/// - `allow_comment` (optional, default: true): 是否允许评论
/// - `pinned` (optional, default: false): 是否置顶
/// - `content_type` (optional, default: post): 内容类型（`post` | `page`）
///
/// # Response
/// 返回 `ApiResponse<AdminPostResponse>`，包含新创建的文章完整信息。
///
/// # Example
/// ```bash
/// curl -X POST -b cookies.txt \
///   -H "Content-Type: application/json" \
///   -d '{"title":"我的第一篇文章","content_md":"# Hello\n\n这是正文"}' \
///   http://localhost:2000/api/v1/admin/posts
/// ```
#[utoipa::path(
    post,
    path = "/api/v1/admin/posts",
    tag = "admin.posts",
    request_body = CreatePostRequest,
    responses(
        (status = 201, description = "文章创建成功", body = ApiResponse<AdminPostResponse>),
        (status = 400, description = "参数错误"),
        (status = 401, description = "未认证"),
        (status = 403, description = "无管理员权限"),
    ),
    security(("jwt" = []))
)]
pub async fn create_post(
    State(state): State<Arc<AppState>>,
    admin: AdminUser,
    headers: HeaderMap,
    grant: Option<Extension<Grant>>,
    Json(mut body): Json<CreatePostRequest>,
) -> AppResult<Json<ApiResponse<AdminPostResponse>>> {
    if grant.as_ref().is_some_and(|g| g.restricted) {
        if body.status.unwrap_or_default() != PostStatus::Draft
            || body.scheduled_at.is_some()
            || body.content_type.is_some_and(|c| !c.is_post())
            || body.custom_html_path.is_some()
        {
            return Err(AppError::Forbidden);
        }
        body.status = Some(PostStatus::Draft);
    }
    let nonce = headers
        .get("idempotency-key")
        .map(|v| {
            v.to_str()
                .ok()
                .filter(|s| !s.is_empty() && s.len() <= 128)
                .ok_or_else(|| AppError::BadRequest("invalid Idempotency-Key".into()))
        })
        .transpose()?;
    if nonce.is_some() && !grant.as_ref().is_some_and(|g| g.has("posts:drafts")) {
        return Err(AppError::Forbidden);
    }
    Ok(Json(ApiResponse::success(
        service::create_once(state, &admin.0, body, nonce).await?,
    )))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/posts/{id}",
    tag = "admin.posts",
    params(("id" = String, Path, description = "文章 ID")),
    request_body = super::dto::UpdatePostRequest,
    responses((status = 200, description = "更新文章", body = ApiResponse<AdminPostResponse>)),
    security(("jwt" = []))
)]
pub async fn update_post(
    State(state): State<Arc<AppState>>,
    admin: AdminUser,
    Path(id): Path<String>,
    headers: HeaderMap,
    grant: Option<Extension<Grant>>,
    Json(body): Json<super::dto::UpdatePostRequest>,
) -> AppResult<Json<ApiResponse<AdminPostResponse>>> {
    let expected = version(&headers)?;
    if let Some(g) = grant
        && g.restricted
    {
        authorize_update(&state, &g, &id, expected, &body).await?;
    }
    Ok(Json(ApiResponse::success(
        service::update_checked(state, &admin.0, &id, body, expected).await?,
    )))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/posts/{id}",
    tag = "admin.posts",
    params(("id" = String, Path, description = "文章 ID")),
    responses((status = 200, description = "删除文章", body = ApiResponse<serde_json::Value>)),
    security(("jwt" = []))
)]
pub async fn delete_post(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    Ok(Json(ApiResponse::success(
        service::delete_post(state, &id).await?,
    )))
}

/// GET /api/v1/admin/posts/{id}/revisions — 列出修订历史（不含正文全文）
#[utoipa::path(
    get,
    path = "/api/v1/admin/posts/{id}/revisions",
    tag = "admin.posts",
    params(("id" = String, Path, description = "文章 ID")),
    responses((status = 200, description = "修订历史列表", body = ApiResponse<Vec<super::revision::RevisionSummary>>)),
    security(("jwt" = []))
)]
pub async fn list_revisions(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path(id): Path<String>,
) -> AppResult<Json<ApiResponse<Vec<super::revision::RevisionSummary>>>> {
    Ok(Json(ApiResponse::success(
        service::list_revisions(state, &id).await?,
    )))
}

/// GET /`api/v1/admin/posts/{id}/revisions/{rev_id`} — 获取单个修订详情
#[utoipa::path(
    get,
    path = "/api/v1/admin/posts/{id}/revisions/{rev_id}",
    tag = "admin.posts",
    params(
        ("id" = String, Path, description = "文章 ID"),
        ("rev_id" = String, Path, description = "修订 ID")
    ),
    responses((status = 200, description = "修订详情", body = ApiResponse<super::revision::Revision>)),
    security(("jwt" = []))
)]
pub async fn get_revision(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    Path((id, rev_id)): Path<(String, String)>,
) -> AppResult<Json<ApiResponse<super::revision::Revision>>> {
    Ok(Json(ApiResponse::success(
        service::get_revision(state, &id, &rev_id).await?,
    )))
}

/// POST /`api/v1/admin/posts/{id}/revisions/{rev_id}/restore` — 回滚到指定修订
#[utoipa::path(
    post,
    path = "/api/v1/admin/posts/{id}/revisions/{rev_id}/restore",
    tag = "admin.posts",
    params(
        ("id" = String, Path, description = "文章 ID"),
        ("rev_id" = String, Path, description = "修订 ID")
    ),
    responses((status = 200, description = "回滚修订", body = ApiResponse<AdminPostResponse>)),
    security(("jwt" = []))
)]
pub async fn restore_revision(
    State(state): State<Arc<AppState>>,
    admin: AdminUser,
    Path((id, rev_id)): Path<(String, String)>,
) -> AppResult<Json<ApiResponse<AdminPostResponse>>> {
    Ok(Json(ApiResponse::success(
        service::restore_revision(state, &admin.0, &id, &rev_id).await?,
    )))
}

/// POST /api/v1/admin/pages/upload — Upload custom HTML/ZIP for a page
pub async fn upload_custom_page(
    State(state): State<Arc<AppState>>,
    _admin: AdminUser,
    mut multipart: Multipart,
) -> AppResult<Json<ApiResponse<serde_json::Value>>> {
    let mut slug: Option<String> = None;
    let mut file_data: Option<(String, Option<String>, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::Multipart(format!("multipart field error: {e}")))?
    {
        match field.name() {
            Some("slug") => {
                slug = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| AppError::BadRequest(format!("failed to read slug: {e}")))?,
                );
            }
            Some("file") => {
                let filename = field.file_name().unwrap_or("untitled").to_string();
                let ct = field.content_type().map(std::string::ToString::to_string);
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("failed to read file: {e}")))?
                    .to_vec();
                file_data = Some((filename, ct, data));
            }
            _ => {}
        }
    }

    let slug = slug
        .filter(|s| !s.trim().is_empty())
        .ok_or(AppError::BadRequest("slug field is required".into()))?;
    let (filename, ct, data) =
        file_data.ok_or(AppError::BadRequest("file field is required".into()))?;

    let path = service::upload_custom_page(state, &slug, filename, ct, data).await?;
    Ok(Json(ApiResponse::success(serde_json::json!({
        "custom_html_path": path
    }))))
}

/// GET /pages/:slug — Render page based on `page_render_mode`
/// - "`custom_html`" → serve custom HTML/ZIP directly
/// - "editor" → render via theme template (like a post, but using page template)
/// - "sections" → render the stored layout through the theme's section templates
pub async fn render_custom_page(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Path(slug): Path<String>,
) -> AppResult<axum::response::Response> {
    let page = super::repository::get_page_by_slug(&state.pool, &slug)
        .await?
        .ok_or(AppError::NotFound(format!("页面 '{slug}' 未找到")))?;

    if page.content_type != ContentType::Page
        || page.status != PostStatus::Published
        || page.visibility != Visibility::Public
    {
        return Err(AppError::NotFound("页面未找到或不可访问".to_string()));
    }

    if page.page_render_mode.as_str() == "custom_html" {
        let path = page
            .custom_html_path
            .as_deref()
            .ok_or_else(|| AppError::NotFound("自定义HTML路径未设置".to_string()))?;
        serve_custom_page_file(&state, path).await
    } else {
        // "editor" mode — render via theme template using content_html
        let ctx = TemplateContext::load(&state).await?;
        let current_lang = crate::infra::i18n_middleware::resolve_language_from_headers(&headers);
        let env = {
            let plugin_guard = state.plugin_manager.read().await;
            crate::modules::theme::engine::build_template_engine(
                &ctx,
                &state.theme_dir,
                &plugin_guard,
                &state.template_env_cache,
                &state.asset_manifest,
                Some(&current_lang),
            )
            .await?
        };
        let content_html = render_page_body(
            &state,
            &ctx.active_theme,
            &env,
            page.id.as_str(),
            &page.page_render_mode,
            page.content_html,
        )
        .await?;
        let tmpl = env
            .get_template("post.html")
            .map_err(|e| AppError::Anyhow(anyhow::anyhow!("template error: {e}")))?;

        let description = seo::meta::extract_description(&content_html, "");
        let og_image = "";
        let seo_meta = seo::meta::build_post_meta_with_content_type(
            &ctx.site_title,
            &ctx.site_url,
            &page.title,
            &slug,
            Some(description.as_str()),
            &content_html,
            "",
            og_image,
            page.content_type,
        );

        let json_ld = seo::meta::build_post_json_ld_with_content_type(
            &ctx.site_title,
            &ctx.site_url,
            &page.title,
            &slug,
            &description,
            "",
            None,
            "",
            page.content_type,
        );

        let html = tmpl
            .render(minijinja::context! {
                site_title => &ctx.site_title,
                seo_meta => seo_meta,
                json_ld => json_ld,
                post => minijinja::context! {
                    title => page.title,
                    content_html => content_html,
                    slug => slug,
                    id => page.id,
                    published_at => "",
                    created_at => "",
                    category_name => "",
                    author_display_name => "",
                },
                comments => Vec::<serde_json::Value>::new(),
                current_user => None::<serde_json::Value>,
            })
            .map_err(|e| AppError::Anyhow(anyhow::anyhow!("render error: {e}")))?;

        let mut response = axum::response::Html(html).into_response();
        crate::shared::security::mark_response_security_profile(
            &mut response,
            crate::shared::security::SECURITY_PROFILE_THEME_HTML,
        );
        Ok(response)
    }
}

async fn serve_custom_page_file(
    state: &AppState,
    custom_html_path: &str,
) -> AppResult<axum::response::Response> {
    let index_path = state.upload_dir.join(custom_html_path).join("index.html");
    let content = match tokio::fs::read_to_string(&index_path).await {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(AppError::NotFound("自定义HTML文件不存在".to_string()));
        }
        Err(e) => return Err(AppError::Io(e)),
    };
    let mut response = axum::response::Html(content).into_response();
    crate::shared::security::mark_response_security_profile(
        &mut response,
        crate::shared::security::SECURITY_PROFILE_CUSTOM_HTML,
    );
    Ok(response)
}

async fn render_page_body(
    state: &AppState,
    theme: &str,
    env: &minijinja::Environment<'static>,
    page_id: &str,
    render_mode: &str,
    markdown_html: String,
) -> AppResult<String> {
    use crate::modules::theme::{
        handler::sections::render_layout,
        sections::{layout::load_page_layout, load_section_schema},
    };

    if render_mode != "sections" {
        return Ok(markdown_html);
    }
    let layout = load_page_layout(&state.pool, page_id).await?;
    if !layout.enabled {
        return Ok(markdown_html);
    }
    let schema = load_section_schema(&state.theme_dir, theme).await?;
    render_layout(env.clone(), layout, schema).await
}
