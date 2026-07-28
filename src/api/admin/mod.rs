pub mod dto;
use actix_web::web::{ServiceConfig, scope};

pub fn config(cfg: &mut ServiceConfig) {
    // Operational / platform admin (download, system, db, announcements, settings,
    // instances, scheduled_tasks, logs, docker, terminal)
    crate::modules::platform::configure_admin_routes(cfg);

    cfg.service(scope("/discussions").configure(crate::modules::community::configure_admin_routes));

    cfg.service(scope("weapons").configure(crate::modules::weapon::configure_admin_routes));

    // /api/admin/users + /api/admin/super_admin
    cfg.configure(crate::modules::identity::configure_admin_routes);

    // Challenge catalog admin (CRUD + build/import/check + sets)
    crate::modules::challenge::configure_admin_routes(cfg);

    cfg.service(
        scope("/events")
            .configure(crate::modules::event::common::api::configure_admin_routes)
            .configure(crate::modules::event::common::api::configure_admin_nested_routes),
    );

    // AWD admin routes
    crate::modules::event::awd_team::api::admin_routes(cfg);
}
