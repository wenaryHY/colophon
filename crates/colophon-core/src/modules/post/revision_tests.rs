#[cfg(test)]
mod revision_tests {
    use crate::modules::post::{
        post_types::{ContentType, NewPostParams, PostStatus, Visibility},
        repository,
        revision::{self, PostSnapshot},
    };
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::str::FromStr;

    async fn new_migrated_pool() -> sqlx::SqlitePool {
        let connect_options = SqliteConnectOptions::from_str("sqlite::memory:")
            .expect("parse sqlite url")
            .foreign_keys(false);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(connect_options)
            .await
            .expect("connect in-memory sqlite");
        crate::db::run_migrations(&pool)
            .await
            .expect("run migrations");
        pool
    }

    async fn create_test_user(pool: &sqlx::SqlitePool, username: &str) -> String {
        let user_id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO users (id, username, email, password_hash, role, display_name)
             VALUES (?, ?, ?, 'hash', 'admin', ?)",
        )
        .bind(&user_id)
        .bind(username)
        .bind(format!("{}@test.com", username))
        .bind(username)
        .execute(pool)
        .await
        .expect("create test user");
        user_id
    }

    async fn insert_post(pool: &sqlx::SqlitePool, author_id: &str, slug: &str) -> String {
        repository::insert_post(
            pool,
            NewPostParams {
                author_id,
                title: "原始标题",
                slug,
                excerpt: None,
                content_md: "原始正文",
                content_html: "<p>原始正文</p>",
                content_document: None,
                cover_media_id: None,
                status: PostStatus::Draft,
                visibility: Visibility::Public,
                category_id: None,
                allow_comment: true,
                pinned: false,
                content_type: ContentType::Post,
                custom_html_path: None,
                page_render_mode: "editor",
                scheduled_at: None,
            },
        )
        .await
        .expect("insert post")
    }

    fn snapshot(title: &str, md: &str, html: &str) -> PostSnapshot {
        PostSnapshot {
            title: title.to_string(),
            content_md: md.to_string(),
            content_html: html.to_string(),
            content_document: None,
        }
    }

    async fn set_max_revisions(pool: &sqlx::SqlitePool, value: &str) {
        crate::modules::setting::repository::upsert(pool, "post_revision_max_count", value)
            .await
            .expect("set post_revision_max_count");
    }

    // ========== 主路径：正文变化时记录修订 ==========

    #[tokio::test]
    async fn records_revision_when_content_changes() {
        let pool = new_migrated_pool().await;
        let author_id = create_test_user(&pool, "author1").await;
        let post_id = insert_post(&pool, &author_id, "post-1").await;

        let before = snapshot("原始标题", "原始正文", "<p>原始正文</p>");
        revision::record_revision_if_content_changed(
            &pool,
            &post_id,
            &before,
            "新正文",
            None,
            &author_id,
        )
        .await
        .expect("record revision");

        let summaries = revision::list_revisions(&pool, &post_id)
            .await
            .expect("list revisions");
        assert_eq!(summaries.len(), 1, "正文变化应产生一条修订");
        assert_eq!(summaries[0].title, "原始标题");
        assert_eq!(summaries[0].content_md_length, "原始正文".len());

        // 快照保存的是「变更前」的内容
        let detail = revision::get_revision(&pool, &post_id, &summaries[0].id)
            .await
            .expect("get revision");
        assert_eq!(detail.content_md, "原始正文");
        assert_eq!(detail.content_html, "<p>原始正文</p>");
        assert_eq!(detail.revision_number, 1);
    }

    // ========== 边界：正文未变化时不记录 ==========

    #[tokio::test]
    async fn skips_revision_when_content_unchanged() {
        let pool = new_migrated_pool().await;
        let author_id = create_test_user(&pool, "author1").await;
        let post_id = insert_post(&pool, &author_id, "post-1").await;

        let before = snapshot("原始标题", "原始正文", "<p>原始正文</p>");
        revision::record_revision_if_content_changed(
            &pool,
            &post_id,
            &before,
            "原始正文",
            None,
            &author_id,
        )
        .await
        .expect("record revision");

        let summaries = revision::list_revisions(&pool, &post_id)
            .await
            .expect("list revisions");
        assert!(summaries.is_empty(), "正文未变化不应产生修订");
    }

    // ========== 回滚：覆盖当前内容，且回滚本身可撤销 ==========

    #[tokio::test]
    async fn restore_overwrites_content_and_archives_current() {
        let pool = new_migrated_pool().await;
        let author_id = create_test_user(&pool, "author1").await;
        let post_id = insert_post(&pool, &author_id, "post-1").await;

        // 记录「原始正文」为修订，然后把文章改成「新正文」
        let before = snapshot("原始标题", "原始正文", "<p>原始正文</p>");
        revision::record_revision_if_content_changed(
            &pool,
            &post_id,
            &before,
            "新正文",
            None,
            &author_id,
        )
        .await
        .expect("record revision");
        revision::repository::update_post_content(
            &pool,
            &post_id,
            "新标题",
            "新正文",
            "<p>新正文</p>",
            None,
        )
        .await
        .expect("update content");

        let summaries = revision::list_revisions(&pool, &post_id)
            .await
            .expect("list revisions");
        revision::restore_revision(&pool, &post_id, &summaries[0].id, &author_id)
            .await
            .expect("restore revision");

        // 内容已恢复到旧版本
        let restored = repository::get_admin_post(&pool, &post_id)
            .await
            .expect("get post")
            .expect("post exists");
        assert_eq!(restored.content_md, "原始正文");
        assert_eq!(restored.title, "原始标题");

        // 回滚前的「新正文」被存档，因此回滚可再次撤销
        let after = revision::list_revisions(&pool, &post_id)
            .await
            .expect("list revisions");
        assert_eq!(after.len(), 2, "回滚前的当前内容应被存档为新修订");
        assert_eq!(after[0].title, "新标题", "最新修订应是回滚前的内容");
    }

    // ========== 边界：FIFO 修剪 ==========

    #[tokio::test]
    async fn prunes_old_revisions_beyond_limit() {
        let pool = new_migrated_pool().await;
        let author_id = create_test_user(&pool, "author1").await;
        let post_id = insert_post(&pool, &author_id, "post-1").await;
        set_max_revisions(&pool, "3").await;

        for i in 0..5 {
            let before = snapshot("标题", &format!("正文 {}", i), "<p>x</p>");
            revision::record_revision_if_content_changed(
                &pool,
                &post_id,
                &before,
                "变化后的正文",
                None,
                &author_id,
            )
            .await
            .expect("record revision");
        }

        let summaries = revision::list_revisions(&pool, &post_id)
            .await
            .expect("list revisions");
        assert_eq!(summaries.len(), 3, "超出上限的旧版本应被修剪");
        assert_eq!(summaries[0].revision_number, 5, "应保留最新的版本号");
    }

    // ========== 边界：上限为 0 表示不限 ==========

    #[tokio::test]
    async fn zero_limit_keeps_all_revisions() {
        let pool = new_migrated_pool().await;
        let author_id = create_test_user(&pool, "author1").await;
        let post_id = insert_post(&pool, &author_id, "post-1").await;
        set_max_revisions(&pool, "0").await;

        for i in 0..4 {
            let before = snapshot("标题", &format!("正文 {}", i), "<p>x</p>");
            revision::record_revision_if_content_changed(
                &pool,
                &post_id,
                &before,
                "变化后的正文",
                None,
                &author_id,
            )
            .await
            .expect("record revision");
        }

        let summaries = revision::list_revisions(&pool, &post_id)
            .await
            .expect("list revisions");
        assert_eq!(summaries.len(), 4, "上限为 0 时不应修剪");
    }

    // ========== 边界：不存在的修订返回 NotFound ==========

    #[tokio::test]
    async fn get_missing_revision_returns_not_found() {
        let pool = new_migrated_pool().await;
        let author_id = create_test_user(&pool, "author1").await;
        let post_id = insert_post(&pool, &author_id, "post-1").await;

        let result = revision::get_revision(&pool, &post_id, "not-exist").await;
        assert!(result.is_err(), "不存在的修订应返回错误");
    }

    // ========== 默认值：未配置时保留 10 条 ==========

    #[tokio::test]
    async fn default_limit_is_ten() {
        let pool = new_migrated_pool().await;
        let max = revision::resolve_max_revisions(&pool).await;
        assert_eq!(max, revision::DEFAULT_MAX_REVISIONS);
    }
}
