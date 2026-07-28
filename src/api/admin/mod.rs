mod announcements;
mod database;
mod docker;
mod download;
pub mod dto;
mod instances;
mod logs;
mod scheduled_tasks;
mod settings;
mod system;
mod terminal;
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

    cfg.service(scope("weapons").configure(crate::modules::weapon::configure_admin_routes));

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
            .configure(crate::modules::event::common::api::configure_admin_nested_routes),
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
