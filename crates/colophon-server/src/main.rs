mod remote;
use clap::{Parser, Subcommand, ValueEnum};
use colophon_core::config::StorageDriver;
use std::path::PathBuf;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CliStorageDriver {
    Sqlite,
    Local,
    S3,
}

impl From<CliStorageDriver> for StorageDriver {
    fn from(value: CliStorageDriver) -> Self {
        match value {
            CliStorageDriver::Sqlite => StorageDriver::Sqlite,
            CliStorageDriver::Local => StorageDriver::Local,
            CliStorageDriver::S3 => StorageDriver::S3,
        }
    }
}

#[derive(Parser)]
#[command(name = "colophon", version, about = "A personal blog engine")]
struct Cli {
    #[command(flatten)]
    remote: remote::Options,
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    #[command(flatten)]
    Remote(remote::Action),
    /// 将数据库内容导出为 JSON 文件，供静态站点生成器使用
    Export {
        /// 导出目标目录（默认 ./export-data）
        #[arg(long, default_value = "./export-data")]
        output: PathBuf,

        /// `SQLite` 数据库文件路径
        #[arg(long, default_value = "colophon.db")]
        database: PathBuf,

        /// 上传文件目录，用于复制媒体文件（默认 ./uploads）
        #[arg(long, default_value = "uploads")]
        upload_dir: PathBuf,
    },
    /// 导出 `OpenAPI` JSON Schema
    Openapi,
    /// 在不同媒体存储后端（sqlite / local / s3）之间迁移媒体文件
    MigrateMedia {
        /// 源存储驱动
        #[arg(long, value_enum)]
        from: CliStorageDriver,

        /// 目标存储驱动
        #[arg(long, value_enum)]
        to: CliStorageDriver,

        /// `SQLite` 数据库文件路径
        #[arg(long, default_value = "colophon.db")]
        database: PathBuf,

        /// 本地上传目录（用于 local 后端读写）
        #[arg(long, default_value = "uploads")]
        upload_dir: PathBuf,

        /// 仅演练统计，不写入目标后端、不删除源对象、不改库
        #[arg(long, default_value_t = false)]
        dry_run: bool,

        /// 覆盖目标后端已存在的同路径对象
        #[arg(long, default_value_t = false)]
        overwrite: bool,

        /// 迁移校验成功后删除源后端对象
        #[arg(long, default_value_t = false)]
        delete_source: bool,
    },
}

fn init_tracing() {
    let log_format = std::env::var("COLOPHON_LOG_FORMAT").unwrap_or_else(|_| "pretty".into());
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "colophon=info,axum=info,tower_http=info".into());

    if log_format == "json" {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_current_span(true)
                    .with_span_list(false)
                    .flatten_event(true),
            )
            .init();
    } else {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(tracing_subscriber::fmt::layer().pretty().with_target(false))
            .init();
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    if !matches!(cli.command, Some(Commands::Remote(_))) {
        init_tracing();
    }

    match cli.command {
        Some(Commands::Remote(action)) => remote::Remote::new(cli.remote, action).run().await,
        Some(Commands::Export {
            output,
            database,
            upload_dir,
        }) => colophon_server::cli::export::run(database, output, upload_dir).await,
        Some(Commands::Openapi) => {
            use utoipa::OpenApi;
            println!(
                "{}",
                colophon_server::bootstrap::openapi::ApiDoc::openapi().to_pretty_json()?
            );
            Ok(())
        }
        Some(Commands::MigrateMedia {
            from,
            to,
            database,
            upload_dir,
            dry_run,
            overwrite,
            delete_source,
        }) => {
            colophon_server::cli::migrate_media::run(
                from.into(),
                to.into(),
                database,
                upload_dir,
                colophon_server::cli::migrate_media::MigrateOptions {
                    dry_run,
                    overwrite,
                    delete_source,
                },
            )
            .await
        }
        None => colophon_server::serve().await,
    }
}
