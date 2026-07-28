mod announcements;
mod database;
mod docker;
mod download;
pub mod dto;
mod event_announcements;
mod event_challenges;
mod event_logs;
mod event_teams;
mod event_users;
mod event_writeups;
mod instances;
mod logs;
mod scheduled_tasks;
mod settings;
mod system;
mod terminal;
mod weapons;
use actix_web::web::{ServiceConfig, scope};

pub fn config(cfg: &mut ServiceConfig) {
    // GET /api/admin/download?key=asd/asd
    cfg.service(download::download);

    cfg.service(
        scope("system")
            // GET /api/admin/system/monitor
            .service(system::get_sys_info)
            // GET /api/admin/system/changelog
            .service(system::get_changelog),
    );

    // POST /api/admin/database/exec_sql
    cfg.service(scope("/database").service(database::exec_sql));

    cfg.service(
        scope("/announcements")
            // GET /api/admin/announcements
            .service(announcements::get_announcements)
            // POST /api/admin/announcements
            .service(announcements::create_announcement)
            // DELETE /api/admin/announcements
            .service(announcements::delete_announcement)
            // PATCH /api/admin/announcements/{announcement_id}
            .service(announcements::patch_announcement),
    );

    cfg.service(
        scope("/discussions").configure(crate::modules::community::configure_admin_routes),
    );

    cfg.service(
        scope("/settings")
            // GET /api/admin/settings
            .service(settings::get_settings)
            // POST /api/admin/settings
            .service(settings::create_setting)
            // DELETE /api/admin/settings
            .service(settings::delete_setting)
            // PATCH /api/admin/settings/{setting_id}
            .service(settings::patch_setting),
    );

    cfg.service(
        scope("weapons")
            .service(weapons::create_weapon)
            .service(weapons::delete_weapon)
            .service(weapons::patch_weapon)
            .service(weapons::get_weapons)
            .service(weapons::upload_weapon),
    );

    // /api/admin/users + /api/admin/super_admin
    cfg.configure(crate::modules::identity::configure_admin_routes);

    // Challenge catalog admin (CRUD + build/import/check + sets)
    crate::modules::challenge::configure_admin_routes(cfg);

    cfg.service(
        scope("/instances")
            // GET /api/admin/instances
            .service(instances::get_instances)
            // GET /api/admin/instances/{instance_id}
            .service(instances::get_instance),
    );

    cfg.service(
        scope("/events")
            .configure(crate::modules::event::common::api::configure_admin_routes)
            .service(
                scope("/{event_id}/users")
                    // POST /api/admin/events/{event_id}/users
                    .service(event_users::add_user)
                    // DELETE /api/admin/events/{event_id}/users
                    .service(event_users::remove_user)
                    // POST /api/admin/events/{event_id}/users/{user_id}/banned
                    .service(event_users::banned_user)
                    // POST /api/admin/events/{event_id}/users/{user_id}/unbanned
                    .service(event_users::unbanned_user)
                    // GET /api/admin/events/{event_id}/users
                    .service(event_users::get_users),
            )
            .service(
                scope("/{event_id}/teams")
                    // POST /api/admin/events/{event_id}/teams
                    .service(event_teams::add_team)
                    // DELETE /api/admin/events/{event_id}/teams
                    .service(event_teams::remove_team)
                    // GET /api/admin/events/{event_id}/teams
                    .service(event_teams::get_teams)
                    // GET /api/admin/events/{event_id}/teams/{team_id}/users
                    .service(event_teams::get_team_members)
                    // POST /api/admin/events/{event_id}/teams/{team_id}/users
                    .service(event_teams::add_user_to_team)
                    // DELETE /api/admin/events/{event_id}/teams/{team_id}/users
                    .service(event_teams::remove_user_from_team)
                    // POST /api/admin/events/{event_id}/teams/{team_id}/banned
                    .service(event_teams::ban_team)
                    // POST /api/admin/events/{event_id}/teams/{team_id}/unbanned
                    .service(event_teams::unbanned_team),
            )
            .service(
                scope("/{event_id}/challenges")
                    // POST /api/admin/events/{event_id}/challenges
                    .service(event_challenges::add_challenge)
                    // DELETE /api/admin/events/{event_id}/challenges
                    .service(event_challenges::remove_challenge)
                    // GET /api/admin/events/{event_id}/challenges
                    .service(event_challenges::get_challenges)
                    // POST /api/admin/events/{event_id}/challenges/hidden
                    .service(event_challenges::hidden_challenges)
                    // POST /api/admin/events/{event_id}/challenges/open
                    .service(event_challenges::open_challenges),
            )
            .service(
                scope("/{event_id}/announcements")
                    // POST /api/admin/events/{event_id}/announcements
                    .service(event_announcements::add_event_announcement)
                    // PATCH /api/admin/events/{event_id}/announcements/{announcement_id}
                    .service(event_announcements::patch_event_announcement)
                    // DELETE /api/admin/events/{event_id}/announcements
                    .service(event_announcements::remove_event_announcement)
                    // GET /api/admin/events/{event_id}/announcements/{announcement_id}
                    .service(event_announcements::get_event_announcement)
                    // GET /api/admin/events/{event_id}/announcements
                    .service(event_announcements::list_event_announcements),
            )
            // GET /api/admin/events/{event_id}/writeups
            .service(scope("/{event_id}/writeups").service(event_writeups::get_all_event_writeups))
            // GET /api/admin/events/{event_id}/logs
            .service(scope("/{event_id}/logs").service(event_logs::get_event_logs)),
    );

    cfg.service(
        scope("/scheduled_tasks")
            // POST /api/admin/scheduled_tasks
            .service(scheduled_tasks::create_scheduled_task)
            // POST /api/admin/scheduled_tasks/{task_id}/run
            .service(scheduled_tasks::run_scheduled_task)
            // DELETE /api/admin/scheduled_tasks
            .service(scheduled_tasks::delete_scheduled_task)
            // PATCH /api/admin/scheduled_tasks/{task_id}
            .service(scheduled_tasks::patch_scheduled_task)
            // GET /api/admin/scheduled_tasks
            .service(scheduled_tasks::get_scheduled_tasks)
            // GET /api/admin/scheduled_tasks/{task_id}
            .service(scheduled_tasks::get_scheduled_task),
    );

    cfg.service(
        scope("/logs")
            // GET /api/admin/logs
            .service(logs::get_logs)
            // GET /api/admin/logs/{log_id}
            .service(logs::get_log),
    );

    cfg.service(
        scope("/docker")
            // GET /api/admin/docker/containers
            .service(docker::get_containers)
            // POST /api/admin/docker/containers/{container_id}/stop
            .service(docker::stop_container)
            // POST /api/admin/docker/containers/{container_id}/start
            .service(docker::start_container)
            // DELETE /api/admin/docker/containers/{container_id}
            .service(docker::delete_container)
            // GET /api/admin/docker/images
            .service(docker::get_images)
            // DELETE /api/admin/docker/images/{image_id}
            .service(docker::delete_image)
            // GET /api/admin/docker/networks
            .service(docker::get_networks)
            // POST /api/admin/docker/networks
            .service(docker::create_network)
            // DELETE /api/admin/docker/networks/{network_id}
            .service(docker::delete_network),
    );

    // GET /api/admin/terminal/ws (WebSocket)
    cfg.service(scope("/terminal").service(terminal::terminal_ws));

    // AWD admin routes
    crate::modules::event::awd_team::api::admin_routes(cfg);
}
