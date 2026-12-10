//! `OpenAPI` 文档定义与 Swagger UI 挂载入口。
//!
//! ## 全局 JWT Security Scheme
//! 通过 `#[openapi(security(("jwt" = [])))]` 为整个文档声明默认安全策略。
//! 在需要认证的接口上重复声明 `security(("jwt" = []))` 即可关联。
//!
//! ## 泛型响应类型处理
//! `ApiResponse<T>` 与 `PaginatedResponse<T>` 是泛型。utoipa 5 移除了 `#[aliases]`，
//! 但 `schemas()` 支持注册泛型具体实例（如 `ApiResponse<LoginResponseData>`），
//! 编译期会为每个具体类型生成独立的具名 schema。

use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Colophon CMS API",
        version = "1.0.0",
        description = "个人博客引擎 / 无头 CMS API 文档",
        license(
            name = "AGPL-3.0",
            url = "https://www.gnu.org/licenses/agpl-3.0.html"
        )
    ),
    paths(
        crate::bootstrap::router::health_check,
        crate::modules::auth::handler::register,
        crate::modules::auth::handler::login,
        crate::modules::auth::handler::logout,
        crate::modules::auth::handler::refresh_token,
        crate::modules::setup::handler::status,
        crate::modules::setup::handler::initialize,
        crate::modules::user::handler::me,
        crate::modules::post::handler::list_admin_posts,
        crate::modules::post::handler::get_admin_post,
        crate::modules::post::handler::create_post,
        crate::modules::post::handler::preview_document,
        crate::modules::post::handler::update_post,
        crate::modules::post::handler::delete_post,
        crate::modules::post::handler::list_revisions,
        crate::modules::post::handler::get_revision,
        crate::modules::post::handler::restore_revision,
        crate::modules::comment::handler::list_admin_comments,
        crate::modules::comment::handler::approve_comment,
        crate::modules::comment::handler::reject_comment,
        crate::modules::comment::handler::delete_comment,
        crate::modules::comment::handler::restore_comment,
        crate::modules::comment::handler::purge_comment,
        crate::modules::media::handler::list_media,
        crate::modules::media::handler::get_media,
        crate::modules::media::handler::delete_media,
        crate::modules::media::handler::rename_media,
        crate::modules::media::handler::update_media_category,
        crate::modules::media::handler::list_media_categories,
        crate::modules::media::handler::create_media_category,
        crate::modules::media::handler::update_media_category_crud,
        crate::modules::media::handler::delete_media_category,
        crate::modules::theme::handler::admin::list_themes,
        crate::modules::theme::handler::admin::activate_theme,
        crate::modules::theme::handler::admin::get_theme_detail,
        crate::modules::theme::handler::admin::save_theme_config,
        crate::modules::theme::handler::admin::delete_theme,
        crate::modules::theme::handler::sections::get_home_layout,
        crate::modules::theme::handler::sections::put_home_layout,
        crate::modules::theme::handler::sections::get_page_layout,
        crate::modules::theme::handler::sections::put_page_layout,
        crate::modules::theme::handler::sections::preview_layout,
        crate::modules::setting::handler::list_settings,
        crate::modules::setting::handler::update_setting,
        crate::modules::setting::handler::update_settings_batch,
        crate::modules::setting::sysinfo::sysinfo,
        crate::modules::backup::handler::create_backup,
        crate::modules::backup::handler::list_backups,
        crate::modules::backup::handler::get_schedule,
        crate::modules::backup::handler::update_schedule,
        crate::modules::backup::handler::delete_backup,
        crate::modules::backup::handler::merge_restore_backup,
        crate::modules::trash::handler::list_trash,
        crate::modules::trash::handler::restore_item,
        crate::modules::trash::handler::purge_item,
        crate::modules::trash::handler::purge_expired,
        crate::modules::webhook::handler::list_webhooks,
        crate::modules::webhook::handler::create_webhook,
        crate::modules::webhook::handler::get_webhook,
        crate::modules::webhook::handler::update_webhook,
        crate::modules::webhook::handler::delete_webhook,
        crate::modules::webhook::handler::list_deliveries,
        crate::modules::api_key::handler::list_api_keys,
        crate::modules::api_key::handler::create_api_key,
        crate::modules::api_key::handler::update_api_key,
        crate::modules::api_key::handler::revoke_api_key,
    ),
    components(
        schemas(
            crate::bootstrap::router::HealthResponse,
            crate::modules::auth::dto::RegisterRequest,
            crate::modules::auth::dto::LoginRequest,
            crate::modules::auth::dto::LoginResponseData,
            crate::modules::auth::dto::AuthUserInfo,
            crate::modules::setup::domain::SetupStage,
            crate::modules::setup::dto::SetupStatusResponse,
            crate::modules::setup::dto::SetupInitializeRequest,
            crate::modules::setup::dto::SetupInitializeResponse,
            crate::modules::user::domain::CurrentUser,
            crate::modules::post::dto::CreatePostRequest,
            crate::modules::post::dto::UpdatePostRequest,
            crate::modules::post::dto::AdminPostResponse,
            crate::modules::post::dto::PublicPostResponse,
            crate::modules::post::domain::AdminPost,
            crate::modules::post::domain::PublicPostSummary,
            crate::modules::post::domain::PublicPostDetail,
            crate::modules::post::revision::RevisionSummary,
            crate::modules::post::revision::Revision,
            crate::modules::category::domain::Category,
            crate::modules::category::dto::CreateCategoryRequest,
            crate::modules::category::dto::UpdateCategoryRequest,
            crate::modules::tag::domain::Tag,
            crate::modules::tag::dto::CreateTagRequest,
            crate::modules::tag::dto::UpdateTagRequest,
            crate::modules::comment::domain::CommentItem,
            crate::modules::comment::domain::AdminCommentItem,
            crate::modules::comment::dto::CreateCommentRequest,
            crate::modules::media::domain::MediaItem,
            crate::modules::media::category_domain::MediaCategory,
            crate::modules::media::dto::RenameMediaRequest,
            crate::modules::media::dto::UpdateCategoryRequest,
            crate::modules::media::dto::CreateMediaCategoryRequest,
            crate::modules::media::dto::UpdateMediaCategoryCrudRequest,
            crate::modules::theme::domain::SelectOption,
            crate::modules::theme::domain::ThemeConfigField,
            crate::modules::theme::domain::ThemeManifest,
            crate::modules::theme::domain::ThemeSummary,
            crate::modules::theme::dto::ThemeDetailResponse,
            crate::modules::theme::dto::SaveThemeConfigRequest,
            crate::modules::theme::dto::ThemeUploadResponse,
            crate::modules::setting::dto::SettingItem,
            crate::modules::setting::dto::UpdateSettingRequest,
            crate::modules::setting::handler::BatchUpdateSettingsRequest,
            crate::modules::setting::sysinfo::SysInfoResponse,
            crate::modules::backup::dto::CreateBackupRequest,
            crate::modules::backup::dto::BackupListResponse,
            crate::modules::backup::dto::BackupScheduleRequest,
            crate::modules::backup::dto::BackupScheduleResponse,
            crate::modules::backup::dto::RestoreProgressResponse,
            crate::modules::trash::domain::TrashItem,
            crate::modules::webhook::domain::Webhook,
            crate::modules::webhook::domain::WebhookDelivery,
            crate::modules::webhook::dto::CreateWebhookRequest,
            crate::modules::webhook::dto::UpdateWebhookRequest,
            crate::modules::api_key::dto::CreateApiKeyRequest,
            crate::modules::api_key::dto::UpdateApiKeyRequest,
            crate::modules::api_key::dto::CreateApiKeyResponse,
            crate::modules::api_key::dto::ApiKeyListItem,
            crate::shared::role::Role,
            crate::modules::post::post_types::PostStatus,
            crate::modules::post::post_types::ContentType,
            crate::modules::post::post_types::Visibility,
            crate::shared::response::PaginationMeta,
            crate::shared::response::ApiResponse<crate::bootstrap::router::HealthResponse>,
            crate::shared::response::ApiResponse<crate::modules::auth::dto::LoginResponseData>,
            crate::shared::response::ApiResponse<crate::modules::setup::dto::SetupStatusResponse>,
            crate::shared::response::ApiResponse<crate::modules::setup::dto::SetupInitializeResponse>,
            crate::shared::response::ApiResponse<crate::modules::user::domain::CurrentUser>,
            crate::shared::response::ApiResponse<crate::modules::post::dto::AdminPostResponse>,
            crate::shared::response::PaginatedResponse<crate::modules::post::dto::AdminPostResponse>,
            crate::shared::response::ApiResponse<crate::shared::response::PaginatedResponse<crate::modules::post::dto::AdminPostResponse>>,
            crate::shared::response::ApiResponse<Vec<crate::modules::post::revision::RevisionSummary>>,
            crate::shared::response::ApiResponse<crate::modules::post::revision::Revision>,
            crate::shared::response::PaginatedResponse<crate::modules::comment::domain::AdminCommentItem>,
            crate::shared::response::ApiResponse<crate::shared::response::PaginatedResponse<crate::modules::comment::domain::AdminCommentItem>>,
            crate::shared::response::ApiResponse<crate::modules::media::domain::MediaItem>,
            crate::shared::response::PaginatedResponse<crate::modules::media::domain::MediaItem>,
            crate::shared::response::ApiResponse<crate::shared::response::PaginatedResponse<crate::modules::media::domain::MediaItem>>,
            crate::shared::response::ApiResponse<Vec<crate::modules::media::category_domain::MediaCategory>>,
            crate::shared::response::ApiResponse<crate::modules::media::category_domain::MediaCategory>,
            crate::shared::response::ApiResponse<Vec<crate::modules::theme::domain::ThemeSummary>>,
            crate::shared::response::ApiResponse<crate::modules::theme::dto::ThemeDetailResponse>,
            crate::shared::response::ApiResponse<Vec<crate::modules::setting::dto::SettingItem>>,
            crate::shared::response::ApiResponse<Vec<crate::modules::backup::dto::BackupListResponse>>,
            crate::shared::response::ApiResponse<crate::modules::backup::dto::BackupScheduleResponse>,
            crate::shared::response::ApiResponse<Vec<crate::modules::backup::dto::RestoreProgressResponse>>,
            crate::shared::response::ApiResponse<Vec<crate::modules::trash::domain::TrashItem>>,
            crate::shared::response::ApiResponse<Vec<crate::modules::webhook::domain::Webhook>>,
            crate::shared::response::ApiResponse<crate::modules::webhook::domain::Webhook>,
            crate::shared::response::ApiResponse<Vec<crate::modules::api_key::dto::ApiKeyListItem>>,
            crate::shared::response::ApiResponse<crate::modules::api_key::dto::CreateApiKeyResponse>,
            crate::shared::response::ApiResponse<crate::modules::api_key::dto::ApiKeyListItem>,
            crate::shared::response::ApiResponse<serde_json::Value>,
            crate::modules::setting::sysinfo::SysInfoResponse,
        )
    ),
    modifiers(&JwtSecurityModifier),
    security(("jwt" = []))
)]
pub struct ApiDoc;

/// 为 `OpenAPI` 文档注入全局 JWT Security Scheme。
///
/// `security(("jwt" = []))` 仅声明某个接口需要名为 `jwt` 的安全策略，
/// 策略本身的具体定义（HTTP header 名、认证方式）由本结构体的 `Modify` 实现提供。
struct JwtSecurityModifier;

impl Modify for JwtSecurityModifier {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "jwt",
                SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::with_description(
                    "Authorization",
                    "JWT access token。格式：`Bearer <token>`。登录接口返回，或从 session cookie 提取。",
                ))),
            );
        }
    }
}
