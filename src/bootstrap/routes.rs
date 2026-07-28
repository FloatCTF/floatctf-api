//! Central HTTP route aggregation — only place that composes module routes.

use actix_web::web;

/// Configure ALL routes on a `ServiceConfig` — single source of truth.
///
/// Used by the HTTP server and integration tests.
pub fn configure_all_routes(cfg: &mut web::ServiceConfig) {
    // ── Player + admin under /api ──
    cfg.service(
        web::scope("/api")
            .configure(crate::api::service_config)
            .service(web::scope("/admin").configure(crate::api::admin_config))
            // AWD player: /api/events/{event_id}/awd/...
            .configure(crate::modules::event::awd_team::api::player_routes),
    );

    // ── AWD internal routes (FlagServer / JudgeServer) ──
    cfg.configure(crate::modules::event::awd_team::api::internal_routes);
}

/// Alias for integration tests.
pub fn configure_routes(cfg: &mut web::ServiceConfig) {
    configure_all_routes(cfg);
}
