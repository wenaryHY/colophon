#[cfg(test)]
mod plugin_manager_tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use sqlx::SqlitePool;
    use tokio::sync::{RwLock, broadcast};

    use crate::{
        config::AppConfig,
        modules::{
            plugin::{
                hook::{HookContext, HookData, PostBeforeSaveData},
                loader::PluginLoader,
                manager::PluginManager,
                manifest::PluginManifest,
                status,
            },
            setup::domain::SetupStage,
        },
        state::AppState,
    };

    fn hello_world_plugin_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("plugins")
            .join("hello-world-a3f9b2c1")
    }

    async fn build_test_state() -> Arc<AppState> {
        let config = AppConfig::load().expect("config should load for plugin manager tests");
        let pool = SqlitePool::connect("sqlite::memory:")
            .await
            .expect("in-memory sqlite pool should open");
        sqlx::query("CREATE TABLE plugins (id TEXT PRIMARY KEY, title TEXT, version TEXT, enabled INTEGER, installed_at TEXT)")
            .execute(&pool).await.unwrap();
        status::ensure_installed(&pool, "hello-world-a3f9b2c1", "Hello", "0.1.0")
            .await
            .unwrap();
        let (event_tx, _) = broadcast::channel(16);
        let plugin_manager = Arc::new(RwLock::new(PluginManager::load()));
        let state = AppState::new(
            config,
            pool,
            event_tx,
            "http://localhost:2000".to_string(),
            "http://localhost:2000/admin".to_string(),
            SetupStage::Completed,
            plugin_manager,
        )
        .expect("AppState should initialize for tests");
        Arc::new(state)
    }

    async fn filtered_title(manager: &PluginManager) -> String {
        let mut ctx = HookContext {
            hook_name: "post.before_save".to_string(),
            data: HookData::PostBeforeSave(PostBeforeSaveData {
                title: "Hello".to_string(),
                content_html: "<p>Body</p>".to_string(),
                excerpt: None,
                slug: "hello".to_string(),
                tags: vec![],
                category_id: None,
                content_type: "post".to_string(),
                request_ip: None,
                user_agent: None,
            }),
        };

        manager
            .hook_registry()
            .dispatch_filter("post.before_save", &mut ctx)
            .await
            .expect("post.before_save wasm filter should execute");

        let HookData::PostBeforeSave(updated) = ctx.data else {
            panic!("wrong variant")
        };
        updated.title
    }

    async fn fixture(ids: &[&str]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let src = hello_world_plugin_dir();
        let toml = tokio::fs::read_to_string(src.join("plugin.toml"))
            .await
            .unwrap();
        for id in ids {
            let dst = root.path().join(id);
            tokio::fs::create_dir(&dst).await.unwrap();
            tokio::fs::write(
                dst.join("plugin.toml"),
                toml.replace("hello-world-a3f9b2c1", id),
            )
            .await
            .unwrap();
            tokio::fs::copy(src.join("plugin.wasm"), dst.join("plugin.wasm"))
                .await
                .unwrap();
        }
        root
    }

    async fn discover(state: &AppState, root: &tempfile::TempDir) -> PluginManager {
        let loader = PluginLoader::new(root.path().to_owned(), env!("CARGO_PKG_VERSION"));
        PluginManager::load_with(loader.discover(&state.pool).await.unwrap())
    }

    #[tokio::test]
    async fn disabled_last_plugin_stays_disabled_after_restart() {
        let state = build_test_state().await;
        let root = fixture(&["hello-world-a3f9b2c1"]).await;
        let manager = discover(&state, &root).await;
        assert!(!manager.is_empty());
        sqlx::query("UPDATE plugins SET enabled = 0")
            .execute(&state.pool)
            .await
            .unwrap();
        let restarted = discover(&state, &root).await;
        assert_eq!(restarted.plugin_names(), manager.plugin_names());
        restarted.init_all(&state).await.unwrap();
        assert_eq!(filtered_title(&restarted).await, "Hello");
    }

    #[tokio::test]
    async fn repeated_initialization_runs_each_filter_once() {
        let state = build_test_state().await;
        let root = fixture(&["hello-world-a3f9b2c1"]).await;
        let manager = discover(&state, &root).await;
        manager.init_all(&state).await.unwrap();
        manager.init_all(&state).await.unwrap();
        assert_eq!(filtered_title(&manager).await, "Hello [Wasm Validated]");
    }

    #[tokio::test]
    async fn toggle_only_replaces_the_selected_plugin() {
        let state = build_test_state().await;
        let a = "hello-world-a3f9b2c1";
        let b = "hello-other-b3f9b2c1";
        let root = fixture(&[a, b]).await;
        let manager = discover(&state, &root).await;
        manager.init_all(&state).await.unwrap();
        assert!(!manager.toggle(&state.pool, b).await.unwrap());
        assert_eq!(filtered_title(&manager).await, "Hello [Wasm Validated]");
        let restarted = discover(&state, &root).await;
        restarted.init_all(&state).await.unwrap();
        assert_eq!(filtered_title(&restarted).await, "Hello [Wasm Validated]");
        assert!(restarted.toggle(&state.pool, b).await.unwrap());
        assert_eq!(
            filtered_title(&restarted).await,
            "Hello [Wasm Validated] [Wasm Validated]"
        );
        assert!(!restarted.toggle(&state.pool, a).await.unwrap());
        assert_eq!(filtered_title(&restarted).await, "Hello [Wasm Validated]");
        assert!(restarted.toggle(&state.pool, "unknown").await.is_err());
        tokio::fs::remove_file(root.path().join(a).join("plugin.wasm"))
            .await
            .unwrap();
        assert!(restarted.toggle(&state.pool, a).await.is_err());
        assert_eq!(status::get_enabled_ids(&state.pool).await.unwrap(), [b]);
    }

    #[tokio::test]
    async fn concurrent_toggles_are_serialized() {
        let state = build_test_state().await;
        let id = "hello-world-a3f9b2c1";
        let root = fixture(&[id]).await;
        let manager = discover(&state, &root).await;
        manager.init_all(&state).await.unwrap();
        let (a, b) = tokio::join!(
            manager.toggle(&state.pool, id),
            manager.toggle(&state.pool, id)
        );
        assert_ne!(a.unwrap(), b.unwrap());
        assert_eq!(status::get_enabled_ids(&state.pool).await.unwrap(), [id]);
        assert_eq!(filtered_title(&manager).await, "Hello [Wasm Validated]");
    }

    #[tokio::test]
    async fn compiled_hooks_pin_bytes_until_disabled_and_revalidate_on_enable() {
        let state = build_test_state().await;
        let id = "hello-world-a3f9b2c1";
        let root = fixture(&[id]).await;
        let manager = discover(&state, &root).await;
        manager.init_all(&state).await.unwrap();
        let path = root.path().join(id).join("plugin.wasm");
        tokio::fs::write(&path, b"broken module").await.unwrap();
        let (first, second) = tokio::join!(filtered_title(&manager), filtered_title(&manager));
        assert_eq!(first, "Hello [Wasm Validated]");
        assert_eq!(second, first);
        assert!(!manager.toggle(&state.pool, id).await.unwrap());
        assert_eq!(filtered_title(&manager).await, "Hello");
        assert!(manager.toggle(&state.pool, id).await.is_err());
        assert!(
            status::get_enabled_ids(&state.pool)
                .await
                .unwrap()
                .is_empty()
        );
        tokio::fs::write(&path, b"\0asm\x01\0\0\0").await.unwrap();
        assert!(manager.toggle(&state.pool, id).await.is_err());
        tokio::fs::copy(hello_world_plugin_dir().join("plugin.wasm"), &path)
            .await
            .unwrap();
        assert!(manager.toggle(&state.pool, id).await.unwrap());
        assert_eq!(filtered_title(&manager).await, "Hello [Wasm Validated]");
    }

    #[tokio::test]
    async fn manager_loads_discovered_wasm_plugins() {
        let empty = PluginManager::load();
        assert!(empty.is_empty());

        let dir = hello_world_plugin_dir();
        let manifest = PluginManifest::from_file(&dir.join("plugin.toml"))
            .expect("hello-world plugin.toml should parse");

        let loader = PluginLoader::new(
            dir.parent().unwrap().to_path_buf(),
            env!("CARGO_PKG_VERSION"),
        );
        assert!(loader.check_version(&manifest).unwrap());

        let discovered = crate::modules::plugin::loader::DiscoveredPlugin {
            manifest,
            dir_path: dir,
        };
        let manager = PluginManager::load_with(vec![discovered]);

        assert!(!manager.is_empty());
        assert_eq!(manager.plugin_names(), vec!["hello-world-a3f9b2c1"]);
        assert_eq!(manager.discovered_manifests().len(), 1);
    }

    #[tokio::test]
    async fn manager_init_all_loads_wasm_and_executes_filter_hook() {
        let dir = hello_world_plugin_dir();
        let manifest = PluginManifest::from_file(&dir.join("plugin.toml"))
            .expect("hello-world plugin.toml should parse");
        let discovered = crate::modules::plugin::loader::DiscoveredPlugin {
            manifest,
            dir_path: dir,
        };

        let manager = PluginManager::load_with(vec![discovered]);
        let state = build_test_state().await;

        manager
            .init_all(&state)
            .await
            .expect("init_all should compile and register hello-world wasm plugin");

        let mut ctx = HookContext {
            hook_name: "post.before_save".to_string(),
            data: HookData::PostBeforeSave(PostBeforeSaveData {
                title: "Hello".to_string(),
                content_html: "<p>Body</p>".to_string(),
                excerpt: None,
                slug: "hello".to_string(),
                tags: vec![],
                category_id: None,
                content_type: "post".to_string(),
                request_ip: None,
                user_agent: None,
            }),
        };

        manager
            .hook_registry()
            .dispatch_filter("post.before_save", &mut ctx)
            .await
            .expect("post.before_save wasm filter should execute");

        match ctx.data {
            HookData::PostBeforeSave(updated) => {
                assert_eq!(updated.title, "Hello [Wasm Validated]");
                assert_eq!(
                    updated.content_html,
                    "<p>Body</p><!-- processed by hello-world-wasm v0.1.0 -->"
                );
            }
            _ => panic!("unexpected hook data variant"),
        }

        // Missing plugin.wasm should be skipped gracefully without failing init_all.
        let temp_dir = tempfile::tempdir().expect("tempdir should create");
        let missing_wasm_manifest: PluginManifest = toml::from_str(
            r#"
[plugin]
id = "no-wasm-plugin"
title = "No Wasm"
version = "0.1.0"
"#,
        )
        .unwrap();
        let missing_manager =
            PluginManager::load_with(vec![crate::modules::plugin::loader::DiscoveredPlugin {
                manifest: missing_wasm_manifest,
                dir_path: temp_dir.path().to_path_buf(),
            }]);
        assert!(missing_manager.init_all(&state).await.is_ok());
    }

    #[cfg(feature = "axum")]
    #[tokio::test]
    async fn manager_collect_routes_returns_router() {
        let manager = PluginManager::load();
        let state = build_test_state().await;
        let _router = manager.collect_routes(&state);
    }

    #[tokio::test]
    async fn manager_shutdown_all_succeeds() {
        let dir = hello_world_plugin_dir();
        let manifest = PluginManifest::from_file(&dir.join("plugin.toml"))
            .expect("hello-world plugin.toml should parse");
        let manager =
            PluginManager::load_with(vec![crate::modules::plugin::loader::DiscoveredPlugin {
                manifest,
                dir_path: dir,
            }]);
        let state = build_test_state().await;

        manager.init_all(&state).await.unwrap();
        assert!(manager.shutdown_all().is_ok());

        let mut env = minijinja::Environment::new();
        assert!(manager.extend_template_env(&mut env).is_ok());
        assert!(manager.collect_assets().is_empty());
    }
}
