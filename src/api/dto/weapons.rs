use crate::entity::weapons;
use sea_orm::entity::prelude::{DateTimeWithTimeZone, Uuid};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct WeaponsDto {
    pub id: Uuid,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub has_file: bool,
    pub download_count: i64,
    pub file_url: String,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

impl From<weapons::Model> for WeaponsDto {
    fn from(m: weapons::Model) -> Self {
        Self {
            id: m.id,
            name: m.name,
            category: m.category,
            description: m.description,
            has_file: m.has_file,
            download_count: m.download_count,
            file_url: m.file_url,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }
    }
}
