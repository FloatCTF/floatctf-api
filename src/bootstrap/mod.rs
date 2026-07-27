//! Application bootstrap — initialization and HTTP server startup.
//!
//! This module contains the startup logic previously in `main.rs`,
//! exposed as a library function for integration testing.

pub mod state;

use actix_cors::Cors;
use actix_web::{App, HttpServer, middleware::Logger, web};
use std::sync::Arc;
use tracing::{error, info};
use tracing_actix_web::TracingLogger;

use crate::{awd::crypto::AwdCrypto, db, log::LogService, scheduler::TaskScheduler};

pub use state::{AppState, AwdDependencies};

/// Initialize and run the FloatCTF HTTP server.
///
/// This is the single entry point for both the binary and integration tests.
/// Returns `Err` if initialization fails (database, Docker, or S3 connection).
pub async fn run() -> std::io::Result<()> {
    // Load environment variables
    dotenvy::dotenv().ok();

    // Set working directory
    let work_dir = std::env::var("WORK_DIR").unwrap_or_else(|_| "./".to_string());
    std::env::set_current_dir(&work_dir).unwrap();

    // Initialize logging
    init_logging();

    let version = env!("CARGO_PKG_VERSION");
    info!("Current working dir = {}, version = {}", work_dir, version);

    // Initialize external services (panics on failure — same as original main.rs)
    let db: db::WebDb = match db::init_db().await {
        Ok(db) => web::Data::new(db),
        Err(e) => {
            error!("init db failed: {}", e);
            panic!("init db failed: {}", e);
        }
    };

    let docker: db::WebDocker = match db::init_docker().await {
        Ok(docker) => web::Data::new(docker),
        Err(e) => {
            error!("init docker failed: {}", e);
            panic!("init docker failed: {}", e);
        }
    };

    let rustfs: db::WebRustfs = match db::init_rustfs().await {
        Ok(rustfs) => web::Data::new(rustfs),
        Err(e) => {
            error!("init rustfs failed: {}", e);
            panic!("init rustfs failed: {}", e);
        }
    };

    // Initialize settings and services
    crate::config::init_settings(&db).await;
    let log_service = LogService::new(db.clone());

    // Initialize scheduler
    let mut task_scheduler = TaskScheduler::new(
        db.clone(),
        docker.clone(),
        rustfs.clone(),
        log_service.clone(),
    );

    task_scheduler
        .init_startup_handlers()
        .await
        .expect("init startup handlers failed!");

    let task_scheduler_arc = std::sync::Arc::new(task_scheduler);
    task_scheduler_arc
        .init_and_recover()
        .await
        .expect("init task scheduler failed!");

    // Start background polling
    let sc_clone = task_scheduler_arc.clone();
    actix_web::rt::spawn(async move {
        sc_clone.start_polling().await;
    });

    // Build and run HTTP server
    let ip = std::env::var("SERVER_LISTEN_IP").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = std::env::var("SERVER_LISTEN_PORT")
        .unwrap_or_else(|_| "8080".to_string())
        .parse::<u16>()
        .unwrap();

    // Create centralized AppState
    let app_state = web::Data::new(AppState::new(
        db.get_ref().clone(),
        docker.get_ref().clone(),
        rustfs.get_ref().clone(),
        log_service.clone(),
        task_scheduler_arc.clone(),
    ));

    // Create AWD dependencies
    let awd_deps = match AwdCrypto::from_env_secret() {
        Ok(crypto) => web::Data::new(AwdDependencies {
            crypto: Arc::new(crypto),
        }),
        Err(e) => {
            error!("Failed to initialize AWD crypto: {}. AWD features will be unavailable.", e);
            web::Data::new(AwdDependencies {
                crypto: Arc::new(AwdCrypto::new(
                    crate::awd::crypto::AwdSecret::new(vec![0u8; 32]),
                )),
            })
        }
    };

    info!("Starting server on {}:{}", ip, port);

    HttpServer::new(move || {
        let cors = build_cors();

        App::new()
            .wrap(Logger::default())
            .wrap(TracingLogger::default())
            .wrap(cors)
            // New centralized state
            .app_data(app_state.clone())
            .app_data(awd_deps.clone())
            // Legacy individual app_data (kept for backward compatibility)
            .app_data(db.clone())
            .app_data(docker.clone())
            .app_data(rustfs.clone())
            .app_data(web::Data::new(log_service.clone()))
            .app_data(web::Data::new(task_scheduler_arc.clone()))
            // All routes registered centrally
            .configure(configure_all_routes)
    })
    .bind((ip, port))?
    .run()
    .await
}

/// Configure ALL routes on a `ServiceConfig` — single source of truth.
///
/// This is used both by the HTTP server and by integration tests.
/// All route scopes are registered here, not scattered across modules.
pub fn configure_all_routes(cfg: &mut web::ServiceConfig) {
    // ── Jeopardy service routes (player-facing) ──
    cfg.service(
        web::scope("/api")
            .configure(crate::api::service_config)
            .service(
                web::scope("/admin")
                    .configure(crate::api::admin_config)
            ),
    );

    // ── AWD player routes ──
    cfg.configure(crate::awd::api::player_routes);

    // ── AWD internal routes (FlagServer / JudgeServer) ──
    cfg.configure(crate::awd::api::internal_routes);
}

/// Configure routes for integration testing (alias for configure_all_routes).
pub fn configure_routes(cfg: &mut web::ServiceConfig) {
    configure_all_routes(cfg);
}

// ── Private helpers ──

fn init_logging() {
    use tracing_appender::rolling;
    use tracing_subscriber::{EnvFilter, fmt::writer::MakeWriterExt};

    let log_dir = std::env::var("LOG_DIR").unwrap_or_else(|_| "./logs".to_string());
    let file_appender = rolling::daily(log_dir, "log");
    let (file_writer, _guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::from_default_env()
                .add_directive("default=info".parse().unwrap()),
        )
        .with_writer(std::io::stdout.and(file_writer))
        .with_timer(tracing_subscriber::fmt::time::ChronoLocal::rfc_3339())
        .init();
}

fn build_cors() -> Cors {
    Cors::default()
        .allowed_origin("http://localhost:3000")
        .allowed_origin("http://127.0.0.1")
        .allow_any_header()
        .allow_any_method()
        .supports_credentials()
        .max_age(3600)
}
