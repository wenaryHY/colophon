pub mod admin;
pub mod bootstrap;
pub mod cli;
pub mod infra;
pub mod modules;
pub mod shared;
pub mod shutdown;
pub mod ws;

pub use colophon_core::{config, db, events, state};

use std::{net::SocketAddr, path::PathBuf, str::FromStr, sync::Arc, time::Duration};

use bootstrap::{config::AppConfig, router::build_router};
use sqlx::ConnectOptions;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use state::AppState;
use tokio::sync::broadcast;

use crate::modules::plugin::{loader::PluginLoader, manager::PluginManager};

async fn init_database(database_url: &str) -> anyhow::Result<sqlx::SqlitePool> {
    let db_options = SqliteConnectOptions::from_str(database_url)?
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5))
        .pragma("synchronous", "NORMAL")
        .pragma("foreign_keys", "ON")
        .pragma("temp_store", "MEMORY")
        .pragma("mmap_size", "268435456")
        .log_slow_statements(
            tracing_log::log::LevelFilter::Warn,
            Duration::from_millis(100),
        );

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(db_options)
        .await?;
    colophon_core::db::run_migrations(&pool).await?;
    Ok(pool)
}

async fn start_webp_conversion_worker(state: &Arc<AppState>) {
    if !state.config.media.webp_enabled {
        return;
    }

    let (tx, handle) = modules::media::worker::start_webp_worker(
        state.pool.clone(),
        state.storage.clone(),
        &state.config.media,
        state.shutdown_token.clone(),
    );
    state.converter_send.lock().await.replace(tx);

    tracing::info!(
        webp_enabled = true,
        max_edge = state.config.media.webp_max_edge,
        max_concurrent = state.config.media.webp_max_concurrent,
        "webp conversion worker started"
    );

    match modules::media::repository::list_pending_conversions(&state.pool).await {
        Ok(pending) if !pending.is_empty() => {
            tracing::info!(
                count = pending.len(),
                "found pending conversions, re-enqueuing"
            );
            for item in pending {
                let sender_guard = state.converter_send.lock().await;
                if let Some(ref tx) = *sender_guard {
                    let job = modules::media::worker::ConversionJob {
                        media_id: item.id.clone(),
                        storage_path: item.storage_path.clone(),
                        mime_type: item.mime_type.clone(),
                        file_size: u64::try_from(item.size_bytes).unwrap_or(0),
                    };
                    let _ = tx.try_send(job);
                }
            }
        }
        Ok(_) => {}
        Err(e) => {
            tracing::warn!(error = %e, "failed to list pending conversions on startup");
        }
    }

    state.webp_worker_handle.lock().await.replace(handle);
}

fn browser_origin(mut addr: SocketAddr) -> String {
    if addr.ip().is_unspecified() {
        addr.set_ip(std::net::Ipv4Addr::LOCALHOST.into());
    }
    format!("http://{addr}")
}

async fn run_http_server(state: Arc<AppState>, app: axum::Router) -> anyhow::Result<()> {
    if state.config.effective_tls().mode != config::TlsMode::Off {
        let acme_result = infra::acme::serve(state.clone(), app).await;
        crate::shutdown::run_shutdown_sequence(&state).await;
        acme_result?;
        return Ok(());
    }

    let addr = SocketAddr::new(state.config.server.host.parse()?, state.config.server.port);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let bound = listener.local_addr()?;
    let origin = browser_origin(bound);
    tracing::info!(listen=%bound,"Colophon: {origin}  Admin: {origin}/admin");
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

    let serve_task = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async {
            let _ = shutdown_rx.await;
        })
        .await
    });

    crate::shutdown::wait_for_shutdown_signal().await;

    let _ = shutdown_tx.send(());
    tracing::info!("notified axum to stop accepting new connections");

    let drain_timeout = Duration::from_secs(state.config.server.graceful_shutdown_timeout_seconds);
    let abort_handle = serve_task.abort_handle();
    tokio::select! {
        result = serve_task => {
            match result {
                Ok(Ok(())) => tracing::info!("axum server drained gracefully"),
                Ok(Err(e)) => tracing::error!(error = %e, "axum server exited with error"),
                Err(join_err) => tracing::error!(error = %join_err, "axum serve task panicked"),
            }
        }
        () = tokio::time::sleep(drain_timeout) => {
            tracing::warn!(
                timeout_secs = drain_timeout.as_secs(),
                "graceful shutdown drain timeout reached, forcing exit"
            );
            abort_handle.abort();
        }
    }

    crate::shutdown::run_shutdown_sequence(&state).await;
    Ok(())
}

pub async fn serve() -> anyhow::Result<()> {
    // Both ring and AWS-LC can be enabled through transitive dependencies.
    // Keep any provider already selected by an embedding application.
    let _ = rustls_acme::rustls::crypto::aws_lc_rs::default_provider().install_default();

    let config = tokio::task::spawn_blocking(AppConfig::load)
        .await
        .map_err(|e| anyhow::anyhow!("config load join error: {e}"))??;
    config.validate()?;

    if !config.auth.turnstile_secret.is_empty() && config.auth.turnstile_site_key.is_empty() {
        tracing::warn!(
            "Turnstile verification is configured (turnstile_secret is set) but turnstile_site_key is empty. \
             The Turnstile widget will not render on the login page, but backend validation is enabled. \
             This is likely a configuration error — set COLOPHON__AUTH__TURNSTILE_SITE_KEY to match."
        );
    }
    tokio::fs::create_dir_all(&config.storage.upload_dir).await?;
    tokio::fs::create_dir_all(&config.theme.theme_dir).await?;
    tokio::fs::create_dir_all(&config.storage.static_dir).await?;

    let pool = init_database(&config.database.url).await?;
    let (event_tx, _rx) = broadcast::channel::<ws::ServerEvent>(256);
    let setup_runtime = modules::setup::service::bootstrap_runtime(&pool).await?;

    let loader = PluginLoader::new(PathBuf::from("plugins"), env!("CARGO_PKG_VERSION"));
    let discovered = loader.discover(&pool).await?;
    let plugin_manager = Arc::new(tokio::sync::RwLock::new(PluginManager::load_with(
        discovered,
    )));
    let discovered_count = plugin_manager.read().await.discovered_manifests().len();
    tracing::info!(
        module = "plugin",
        discovered = discovered_count,
        "PluginManager initialized with Wasm runtime"
    );

    let storage_upload_dir = AppConfig::resolve_path(&config.storage.upload_dir)?;
    let storage = colophon_core::infra::storage::build_storage_backend(
        &config.storage,
        pool.clone(),
        storage_upload_dir,
    )
    .await?;

    let state = Arc::new(
        AppState::new(
            config.clone(),
            pool,
            event_tx,
            setup_runtime.site_url,
            setup_runtime.admin_url,
            setup_runtime.stage,
            plugin_manager.clone(),
        )?
        .with_storage(storage),
    );

    state.plugin_manager.write().await.init_all(&state).await?;
    {
        let resolver = Arc::new(modules::webhook::dns::TokioDnsResolver);
        let dispatcher = modules::webhook::dispatcher::WebhookDispatcher::new(
            state.pool.clone(),
            config.webhook.clone(),
            resolver,
        );
        let hooks = dispatcher.into_hooks();
        state
            .plugin_manager
            .read()
            .await
            .hook_registry()
            .register("webhook", hooks)
            .await;
    }
    modules::backup::scheduler::start_backup_scheduler(state.clone()).await?;
    modules::trash::scheduler::start_trash_scheduler(state.clone()).await?;

    let post_scheduler_state = state.clone();
    let post_scheduler_cancel = state.shutdown_token.clone();
    tokio::spawn(async move {
        modules::post::scheduler::start_post_scheduler(post_scheduler_state, post_scheduler_cancel)
            .await;
    });

    start_webp_conversion_worker(&state).await;

    if let Err(e) = infra::file_watcher::spawn_theme_watcher(state.clone(), &state.theme_dir).await
    {
        tracing::warn!(error = ?e, "failed to start theme file watcher; continuing without hot-reload");
    }

    let app = build_router(state.clone()).await;
    run_http_server(state, app).await
}

#[cfg(test)]
mod startup_tests {
    use super::browser_origin;
    #[test]
    fn browser_urls_only_substitute_wildcard_hosts() {
        for (bind, origin) in [
            ("0.0.0.0:2000", "http://127.0.0.1:2000"),
            ("[::]:8123", "http://127.0.0.1:8123"),
            ("[::1]:2000", "http://[::1]:2000"),
            ("192.0.2.1:2000", "http://192.0.2.1:2000"),
        ] {
            assert_eq!(browser_origin(bind.parse().unwrap()), origin);
        }
    }
}
