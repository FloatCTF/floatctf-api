//! AWD API handlers — admin, player, and internal endpoints.

pub mod admin;
pub mod auth;
pub mod dto;
pub mod internal;
pub mod player;

use actix_web::web;

/// Register AWD admin routes (authenticated via SuperAdmin).
pub fn admin_routes(cfg: &mut web::ServiceConfig) {
    use actix_web::web::scope;
    cfg.service(
        scope("/awd")
            .service(admin::create_awd_event)
            .service(admin::start_awd_event)
            .service(admin::pause_awd_event)
            .service(admin::resume_awd_event)
            .service(admin::finish_awd_event)
            .service(admin::ban_team)
            .service(admin::unban_team)
            .service(admin::adjust_score)
            .service(admin::admin_reset_gamebox)
            .service(admin::deploy_awd_event)
            .service(admin::run_precheck)
            .service(admin::admin_reset_gamebox_v2)
            .service(admin::get_prechecks)
            .service(admin::get_judge_batches)
            .service(admin::archive_event)
            .service(admin::rotate_tokens)
            .service(admin::update_network)
            .service(admin::get_event_scores),
    );
}

/// Register AWD player routes (authenticated via User).
pub fn player_routes(cfg: &mut web::ServiceConfig) {
    use actix_web::web::scope;
    cfg.service(
        scope("/awd")
            .service(player::get_my_gameboxes)
            .service(player::reset_my_gamebox)
            .service(player::submit_flag)
            .service(player::get_scores)
            .service(player::get_wireguard_config),
    );
}

/// Register AWD internal routes (authenticated via internal token).
pub fn internal_routes(cfg: &mut web::ServiceConfig) {
    use actix_web::web::scope;
    cfg.service(
        scope("/internal/awd")
            .service(internal::issue_flag)
            .service(internal::judge_callback)
            .service(internal::event_health),
    );
}
