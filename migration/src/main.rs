//! CLI: apply / status / check FloatCTF schema migrations.
//!
//! ```text
//! DATABASE_URL=postgres://... cargo run -p floatctf-migration -- up
//! DATABASE_URL=postgres://... cargo run -p floatctf-migration -- status
//! DATABASE_URL=postgres://... cargo run -p floatctf-migration -- check
//! ```

use clap::{Parser, Subcommand};
use floatctf_migration::{migrate_status, migrate_up, schema_check};
use tracing::{error, info};

#[derive(Parser, Debug)]
#[command(name = "floatctf-migration", about = "FloatCTF DB schema migrations")]
struct Cli {
    /// PostgreSQL connection string (default: DATABASE_URL env).
    #[arg(long, env = "DATABASE_URL")]
    database_url: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Apply all pending migrations (base + AWD).
    Up,
    /// Show applied / pending migration status.
    Status,
    /// Verify expected core + AWD tables exist in the live database.
    Check {
        /// Exit non-zero if any expected table is missing (default true).
        #[arg(long, default_value_t = true)]
        strict: bool,
    },
}

#[async_std::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("floatctf_migration=info".parse().unwrap()),
        )
        .init();

    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Up => {
            info!("running migrations…");
            migrate_up(&cli.database_url).await.map(|_| {
                info!("migrations applied");
            })
        }
        Commands::Status => {
            info!("migration status:");
            migrate_status(&cli.database_url).await
        }
        Commands::Check { strict } => match schema_check::check_schema(&cli.database_url).await {
            Ok(report) => {
                info!("{}", report.summary());
                if !report.missing_core.is_empty() {
                    error!("missing core tables: {:?}", report.missing_core);
                }
                if !report.missing_awd.is_empty() {
                    error!("missing AWD tables: {:?}", report.missing_awd);
                }
                if !report.extra.is_empty() {
                    info!("extra tables (ignored): {:?}", report.extra);
                }
                if strict && !report.ok() {
                    error!("schema check failed");
                    std::process::exit(1);
                }
                Ok(())
            }
            Err(e) => Err(e),
        },
    };

    if let Err(e) = result {
        error!("migration error: {e}");
        std::process::exit(1);
    }
}
