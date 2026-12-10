use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser)]
#[command(name = "colophon-schema", about = "Colophon Schema-as-Code generator")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 从 schemas/*.toml 生成代码和迁移 SQL
    Generate {
        /// Schema 文件目录（默认 ./schemas）
        #[arg(long, default_value = "schemas")]
        schema_dir: PathBuf,

        /// 项目根目录（默认当前目录）
        #[arg(long, default_value = ".")]
        project_root: PathBuf,
    },
}

#[allow(clippy::unnecessary_wraps)]
fn main() -> anyhow::Result<()> {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "colophon_schema_cli=info".into());
    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer().pretty().with_target(false))
        .init();

    let cli = Cli::parse();
    match cli.command {
        Commands::Generate {
            schema_dir,
            project_root,
        } => colophon_schema_cli::generate::run(&project_root, &schema_dir),
    }
}
