use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{
    modules::{
        post::{
            post_types::{PostStatus, Visibility},
            repository as post_repository,
        },
        setting::repository as setting_repository,
    },
    shared::{
        auth::AuthUser,
        error::{AppError, AppResult},
        http::require_non_empty,
        response::{action_json, deleted_json, PaginatedResponse},
    },
    state::AppState,
    ws::ServerEvent,
};

use crate::modules::plugin::hook::{CommentBeforeCreateData, HookContext, HookData};

use super::{
    domain::{AdminCommentItem, CommentItem},
    dto::{CommentQuery, CreateCommentRequest},
    repository,
};

fn moderation_status(mode: &str, has_approved_comment: bool) -> &'static str {
    match mode {
        "none" => "approved",
        "first_comment" if has_approved_comment => "approved",
        _ => "pending",
    }
}

pub async fn list_post_comments(state: Arc<AppState>, slug: &str) -> AppResult<Vec<CommentItem>> {
    tracing::debug!(
        module = "comment",
        event = "list_post_comments",
        slug = %slug,
        "listing approved post comments"
    );
    let post = post_repository::find_comment_target(&state.pool, slug)
        .await?
        .ok_or(AppError::NotFound(format!("文章 '{}' 未找到", slug)))?;
    Ok(repository::list_approved_for_post(&state.pool, &post.id).await?)
}

pub async fn create_comment(
    state: Arc<AppState>,
    auth: &AuthUser,
    slug: &str,
    body: CreateCommentRequest,
) -> AppResult<serde_json::Value> {
    require_non_empty(&body.content, "comment content").map_err(|e| {
        tracing::warn!(
            module = "comment",
            event = "create_rejected_empty",
            user_id = %auth.id,
            slug = %slug,
            "comment creation rejected"
        );
        e
    })?;

    let allow_comment = setting_repository::get_bool(&state.pool, "allow_comment", true).await?;
    // 注意：handler 层已通过 AuthUser extractor 强制要求登录，
    // 因此 comment_require_login setting 语义上已是"允许游客评论"（当前 AuthUser 已隐含登录），
    // 此处只保留 allow_comment 总开关检查。
    if !allow_comment {
        tracing::warn!(
            module = "comment",
            event = "create_rejected_disabled",
            user_id = %auth.id,
            slug = %slug,
            "comment creation rejected"
        );
        return Err(AppError::Forbidden);
    }

    let max_length =
        setting_repository::get_string(&state.pool, "comment_max_length", "2000").await?;
    let max_length = max_length.parse::<usize>().unwrap_or(2000);
    if body.content.chars().count() > max_length {
        tracing::warn!(
            module = "comment",
            event = "create_rejected_too_long",
            user_id = %auth.id,
            slug = %slug,
            content_length = body.content.chars().count(),
            max_length = max_length,
            "comment creation rejected"
        );
        return Err(AppError::BadRequest("comment is too long".into()));
    }

    // 速率限制：同一用户在 COMMENT_COOLDOWN_SECONDS 秒内只能提交一条评论（内存实现，零 DB 查询）
    check_rate_limit(&state.comment_rate_limiter, &auth.id).await?;

    let post = post_repository::find_comment_target(&state.pool, slug)
        .await?
        .ok_or(AppError::NotFound(format!("文章 '{}' 未找到", slug)))?;
    if post.status != PostStatus::Published
        || post.visibility != Visibility::Public
        || !post.allow_comment
    {
        tracing::warn!(
            module = "comment",
            event = "create_rejected_post_state",
            user_id = %auth.id,
            slug = %slug,
            post_status = %post.status,
            post_visibility = %post.visibility,
            post_allow_comment = post.allow_comment,
            "comment creation rejected"
        );
        return Err(AppError::Forbidden);
    }

    let moderation_mode =
        setting_repository::get_string(&state.pool, "comment_moderation_mode", "all").await?;
    let has_approved = repository::count_approved_by_user(&state.pool, &auth.id).await? > 0;
    let status = moderation_status(&moderation_mode, has_approved);

    tracing::info!(
        module = "comment",
        event = "create_attempt",
        user_id = %auth.id,
        username = %auth.username,
        slug = %slug,
        moderation_mode = %moderation_mode,
        has_approved_comment = has_approved,
        final_status = %status,
        "creating comment"
    );

    // comment.before_create filter hook：允许插件在写 DB 前修改评论内容
    let mut content = body.content.trim().to_string();
    let hook_registry = state.plugin_manager.read().await.hook_registry().clone();
    let mut comment_ctx = HookContext {
        hook_name: "comment.before_create".into(),
        data: HookData::CommentBeforeCreate(CommentBeforeCreateData {
            content: content.clone(),
            author_name: auth.username.clone(),
            author_email: None,
            post_id: post.id.clone(),
            post_title: post.title.clone(),
            request_ip: None,
        }),
    };
    hook_registry
        .dispatch_filter("comment.before_create", &mut comment_ctx)
        .await?;
    // 从 comment_ctx.data 中提取可能被 Filter 修改的 content
    if let HookData::CommentBeforeCreate(modified) = comment_ctx.data {
        content = modified.content;
    }

    let content = ammonia::clean(&content);

    let (comment_id, created_at) = repository::insert_comment(
        &state.pool,
        &post.id,
        &auth.id,
        &content,
        body.parent_id.as_deref(),
        status,
    )
    .await?;

    // 通过 WebSocket 广播评论创建事件（管理后台实时刷新）
    let event = ServerEvent::CommentCreated {
        id: comment_id.clone(),
        post_id: post.id.clone(),
        author_name: auth.username.clone(),
        content: content.clone(),
        status: status.to_string(),
        created_at: created_at.clone(),
    };
    if let Err(e) = state.event_tx.send(event) {
        tracing::warn!(
            module = "comment",
            error = %e,
            "failed to broadcast CommentCreated event"
        );
    }

    // 直接通过的评论也推送 WS，前台文章页实时显示
    if status == "approved" {
        if let Err(e) = state.event_tx.send(ServerEvent::CommentApproved {
            id: comment_id.clone(),
            post_id: post.id.clone(),
            author_name: auth.username.clone(),
            content: content.clone(),
            created_at,
        }) {
            tracing::warn!(
                module = "comment",
                error = %e,
                "failed to broadcast CommentApproved event"
            );
        }
    }

    // 待审核评论：后台异步通知管理员（不阻塞响应，失败仅记日志）
    if status == "pending" {
        spawn_pending_comment_notification(
            &state,
            post.title.clone(),
            auth.username.clone(),
            content.clone(),
        );
    }

    tracing::info!(
        module = "comment",
        event = "create_success",
        comment_id = %comment_id,
        post_id = %post.id,
        user_id = %auth.id,
        status = %status,
        "comment created"
    );

    Ok(serde_json::json!({
        "id": comment_id,
        "status": status,
    }))
}

/// 通知邮件中评论摘要的最大字符数
const COMMENT_NOTIFICATION_EXCERPT_CHARS: usize = 200;

/// 待审核评论的管理员邮件通知（fire-and-forget）。
///
/// - 邮件未启用或配置不完整时立刻返回，零额外开销
/// - 在后台任务中发送，不阻塞评论创建的响应
fn spawn_pending_comment_notification(
    state: &Arc<AppState>,
    post_title: String,
    author_name: String,
    content: String,
) {
    if crate::modules::mail::is_skipped(&state.config.mail) {
        return;
    }

    let mail_config = state.config.mail.clone();
    let pool = state.pool.clone();
    let site_url = state.site_url.clone();
    let excerpt: String = content
        .chars()
        .take(COMMENT_NOTIFICATION_EXCERPT_CHARS)
        .collect();

    tokio::spawn(async move {
        let admin_email =
            match crate::modules::user::repository::find_first_admin_email(&pool).await {
                Ok(Some(email)) => email,
                Ok(None) => return,
                Err(e) => {
                    tracing::warn!(module = "comment", error = %e, "failed to lookup admin email");
                    return;
                }
            };

        let base = site_url.read().await.trim_end_matches('/').to_string();
        let moderate_url = format!("{base}/admin/comments");
        if let Err(e) = crate::modules::mail::notify_pending_comment(
            &mail_config,
            &admin_email,
            &post_title,
            &author_name,
            &excerpt,
            &moderate_url,
        )
        .await
        {
            tracing::warn!(module = "comment", error = %e, "failed to send comment notification");
        }
    });
}

pub async fn my_comments(
    state: Arc<AppState>,
    auth: &AuthUser,
    query: CommentQuery,
) -> AppResult<PaginatedResponse<AdminCommentItem>> {
    tracing::debug!(
        module = "comment",
        event = "list_my_comments",
        user_id = %auth.id,
        page = query.page.unwrap_or(1),
        page_size = query.page_size.unwrap_or(20),
        "listing user comments"
    );
    let (page, page_size, offset) = query.pagination().normalized(20, 100);
    let items = repository::list_by_user(&state.pool, &auth.id, page_size, offset).await?;
    let total = repository::count_by_user(&state.pool, &auth.id).await?;
    Ok(PaginatedResponse::new(items, page, page_size, total))
}

pub async fn delete_own_comment(
    state: Arc<AppState>,
    auth: &AuthUser,
    id: &str,
) -> AppResult<serde_json::Value> {
    let deleted = repository::soft_delete_owned(&state.pool, id, &auth.id).await?;
    if !deleted {
        tracing::warn!(
            module = "comment",
            event = "delete_own_not_found",
            comment_id = %id,
            user_id = %auth.id,
            "own comment delete rejected"
        );
        return Err(AppError::NotFound("评论未找到".to_string()));
    }
    tracing::info!(
        module = "comment",
        event = "delete_own_success",
        comment_id = %id,
        user_id = %auth.id,
        "own comment deleted"
    );
    deleted_json()
}

pub async fn list_admin_comments(
    state: Arc<AppState>,
    query: CommentQuery,
) -> AppResult<PaginatedResponse<AdminCommentItem>> {
    let (page, page_size, offset) = query.pagination().normalized(20, 100);
    let items =
        repository::list_admin(&state.pool, query.status.as_deref(), page_size, offset).await?;
    let total = repository::count_admin(&state.pool, query.status.as_deref()).await?;
    Ok(PaginatedResponse::new(items, page, page_size, total))
}

pub async fn approve_comment(state: Arc<AppState>, id: &str) -> AppResult<serde_json::Value> {
    // 先查数据再更新，以便 WS 事件包含完整信息
    let comment = repository::find_by_id_for_event(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound(format!("评论 '{}' 未找到", id)))?;

    repository::update_status(&state.pool, id, "approved").await?;

    // WS：前台文章页实时显示审核通过的评论
    let event = ServerEvent::CommentApproved {
        id: comment.id,
        post_id: comment.post_id,
        author_name: comment.author_name,
        content: comment.content,
        created_at: comment.created_at,
    };
    if let Err(e) = state.event_tx.send(event) {
        tracing::warn!(
            module = "comment",
            error = %e,
            "failed to broadcast CommentApproved event"
        );
    }

    action_json("approved", true)
}

pub async fn reject_comment(state: Arc<AppState>, id: &str) -> AppResult<serde_json::Value> {
    // reject 暂无专门 WS 事件（仅管理后台可见，管理员主动刷新即可）
    repository::update_status(&state.pool, id, "rejected").await?;
    action_json("rejected", true)
}

pub async fn delete_comment(state: Arc<AppState>, id: &str) -> AppResult<serde_json::Value> {
    repository::soft_delete_admin(&state.pool, id).await?;

    // WS：通知管理后台评论已删除
    let event = ServerEvent::CommentDeleted { id: id.to_string() };
    if let Err(e) = state.event_tx.send(event) {
        tracing::warn!(
            module = "comment",
            error = %e,
            "failed to broadcast CommentDeleted event"
        );
    }

    deleted_json()
}

pub async fn restore_comment(state: Arc<AppState>, id: &str) -> AppResult<serde_json::Value> {
    let restored = repository::restore_deleted_admin(&state.pool, id).await?;
    if !restored {
        return Err(AppError::NotFound(format!("评论 '{}' 未找到", id)));
    }
    action_json("restored", true)
}

pub async fn purge_comment(state: Arc<AppState>, id: &str) -> AppResult<serde_json::Value> {
    let purged = repository::purge_admin(&state.pool, id).await?;
    if !purged {
        return Err(AppError::NotFound(format!("评论 '{}' 未找到", id)));
    }
    action_json("purged", true)
}

/// 评论发帖限流：同一用户在 COMMENT_COOLDOWN_SECONDS 秒内只能发一条评论。
/// 使用内存 HashMap 替代 DB 查询，零额外 I/O 开销。
const COMMENT_COOLDOWN_SECONDS: u64 = 10;

async fn check_rate_limit(
    limiter: &tokio::sync::Mutex<std::collections::HashMap<String, Instant>>,
    user_id: &str,
) -> AppResult<()> {
    let now = Instant::now();
    let mut map = limiter.lock().await;

    // 清理过期条目，避免 HashMap 无限增长
    map.retain(|_key, &mut last_time| {
        now.duration_since(last_time) < Duration::from_secs(COMMENT_COOLDOWN_SECONDS)
    });

    if let Some(&last_time) = map.get(user_id) {
        let elapsed = now.duration_since(last_time);
        if elapsed < Duration::from_secs(COMMENT_COOLDOWN_SECONDS) {
            let remaining = COMMENT_COOLDOWN_SECONDS.saturating_sub(elapsed.as_secs());
            return Err(AppError::BadRequest(format!(
                "评论发送过快，请 {} 秒后再试",
                remaining
            )));
        }
    }

    map.insert(user_id.to_string(), now);
    Ok(())
}
