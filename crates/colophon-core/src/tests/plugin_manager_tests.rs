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
        let (event_tx, _) = broadcast::channel(16);
        let plugin_manager = Arc::new(RwLock::new(PluginManager::load().await));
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

    #[tokio::test]
    async fn manager_loads_discovered_wasm_plugins() {
        let empty = PluginManager::load().await;
        assert!(empty.is_empty());

        let dir = hello_world_plugin_dir();
        let manifest = PluginManifest::from_file(&dir.join("plugin.toml"))
            .expect("hello-world plugin.toml should parse");

        let loader = PluginLoader::new(dir.parent().unwrap().to_path_buf(), "1.0.0");
        assert!(loader.check_version(&manifest).unwrap());

        let discovered = crate::modules::plugin::loader::DiscoveredPlugin {
            manifest,
            dir_path: dir,
        };
        let manager = PluginManager::load_with(vec![discovered]).await;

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

        let manager = PluginManager::load_with(vec![discovered]).await;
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
            }])
            .await;
        assert!(missing_manager.init_all(&state).await.is_ok());
    }

    #[cfg(feature = "axum")]
    #[tokio::test]
    async fn manager_collect_routes_returns_router() {
        let manager = PluginManager::load().await;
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
            }])
            .await;
        let state = build_test_state().await;

        manager.init_all(&state).await.unwrap();
        assert!(manager.shutdown_all().await.is_ok());

        let mut env = minijinja::Environment::new();
        assert!(manager.extend_template_env(&mut env).is_ok());
        assert!(manager.collect_assets().is_empty());
    }
}
