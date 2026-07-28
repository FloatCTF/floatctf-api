mod announcements;
pub mod download;
mod uploads;
pub use crate::modules::event::common::api::{
    __get_scoreboard, __get_trend, ScoreboardItem, TrendItem,
};
use actix_web::web::{ServiceConfig, scope};

pub fn config(cfg: &mut ServiceConfig) {
    // POST /api/admin/session
    cfg.configure(crate::modules::identity::configure_session_routes);
    // Player identity: /api/users/*
    cfg.configure(crate::modules::identity::configure_player_routes);
    // GET /api/weapons
    cfg.service(scope("/weapons").configure(crate::modules::weapon::configure_player_routes));

    // GET /api/announcements
    cfg.service(scope("/announcements").service(announcements::get_announcements));

    // GET /api/discussions/**
    cfg.service(
        scope("/discussions").configure(crate::modules::community::configure_player_routes),
    );

    // POST /api/uploads/image
    cfg.service(
        scope("/uploads")
            .service(uploads::upload_image)
            .service(uploads::upload_avatar),
    );

    cfg.service(
        scope("/submit").configure(crate::modules::event::jeopardy::api::configure_submit_routes),
    );

    // Challenge catalog player (challenges, sets, writeups, solves)
    crate::modules::challenge::configure_player_routes(cfg);

    cfg.service(
        scope("/instances")
            .configure(crate::modules::event::jeopardy::api::configure_instance_routes),
    );
    cfg.service(
        scope("/events").configure(crate::modules::event::common::api::configure_player_routes),
    );
}

/// DynamicScore loader — implementation under modules/event/jeopardy domain.
pub use crate::modules::event::jeopardy::domain::scoring::calculate_next_dynamic_score;
