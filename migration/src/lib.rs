//! FloatCTF schema migrator.
//!
//! SQL sources remain under `../src/sql/{init,awd}/` and are applied via
//! `include_str!` + `execute_unprepared` so semantics stay identical to the
//! historical Docker init / manual AWD scripts.

pub use sea_orm_migration::prelude::*;

mod m0001_base_schema;
mod m0002_base_extensions;
mod m0100_awd_schema;
mod m0101_scheduler_retry;
pub mod schema_check;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m0001_base_schema::Migration),
            Box::new(m0002_base_extensions::Migration),
            Box::new(m0100_awd_schema::Migration),
            Box::new(m0101_scheduler_retry::Migration),
        ]
    }
}

/// Run all pending migrations against `DATABASE_URL`.
pub async fn migrate_up(database_url: &str) -> Result<(), DbErr> {
    let db = sea_orm::Database::connect(database_url).await?;
    Migrator::up(&db, None).await
}

/// Print applied / pending migration status.
pub async fn migrate_status(database_url: &str) -> Result<(), DbErr> {
    let db = sea_orm::Database::connect(database_url).await?;
    Migrator::status(&db).await
}
