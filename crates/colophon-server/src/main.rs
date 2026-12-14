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
#[command(
    name = "colophon",
    version,
    about = "Run the Colophon CMS or manage a remote site"
)]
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
    /// Export site content as JSON for static site generators.
    Export {
        /// Output directory.
        #[arg(long, default_value = "./export-data")]
        output: PathBuf,

        /// Path to the site database.
        #[arg(long, default_value = "colophon.db")]
        database: PathBuf,

        /// Directory containing the media files to copy.
        #[arg(long, default_value = "uploads")]
        upload_dir: PathBuf,
    },
    #[command(about = "Print the OpenAPI schema as JSON")]
    Openapi,
    #[command(about = "Migrate media between SQLite, local storage and S3")]
    MigrateMedia {
        /// Source storage driver.
        #[arg(long, value_enum)]
        from: CliStorageDriver,

        /// Destination storage driver.
        #[arg(long, value_enum)]
        to: CliStorageDriver,

        /// Path to the site database.
        #[arg(long, default_value = "colophon.db")]
        database: PathBuf,

        /// Directory for the local storage driver.
        #[arg(long, default_value = "uploads")]
        upload_dir: PathBuf,

        /// Show the migration plan without changing data.
        #[arg(long, default_value_t = false)]
        dry_run: bool,

        /// Replace existing objects at the destination.
        #[arg(long, default_value_t = false)]
        overwrite: bool,

        /// Delete source objects after verifying the migration.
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
