//! HTTP handlers for common event operations.

pub mod admin;
pub mod player;

pub use admin::{
    CreateEventRequest, DataEventChallenge, DataEventChallengeSolve, DataPresent,
    PatchEventRequest, ReportTeam, ReportUser,
};
pub use player::{
    __get_scoreboard, __get_trend, CreateUserTeam, EventChallengeResult, EventInfo,
    EventInstanceResult, EventStatus, EventTeamMemberResult, EventTeamResult, ScoreboardItem,
    TrendItem, TrendPoint,
};

use actix_web::web::{self, ServiceConfig};

/// Register player common event routes under an existing `/events` scope.
pub fn configure_player_routes(cfg: &mut ServiceConfig) {
    cfg.service(player::get_events)
        .service(player::get_event_challenges)
        .service(player::get_event)
        .service(player::get_event_capabilities)
        .service(player::get_event_instances)
        .service(player::get_event_challenge_instance)
        .service(player::get_scoreboard)
        .service(player::get_announcements)
        .service(player::get_trend)
        .service(player::get_own_wp)
        .service(player::join_event)
        .service(player::leave_event)
        .service(player::create_team)
        .service(player::join_team)
        .service(player::quit_team);
}

/// Register admin common event routes under an existing `/events` scope.
pub fn configure_admin_routes(cfg: &mut ServiceConfig) {
    cfg.service(admin::create_event)
        .service(admin::delete_event)
        .service(admin::patch_event)
        .service(admin::get_events)
        .service(admin::get_event)
        .service(admin::get_data)
        .service(admin::get_report);
}
