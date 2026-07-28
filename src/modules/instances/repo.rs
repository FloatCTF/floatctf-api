//! Persistence operations for generic challenge instances.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait,
    IntoActiveModel, QueryFilter,
};
use uuid::Uuid;

use crate::entity::{instances, sea_orm_active_enums::InstanceStatus};

pub async fn find_owned_running(
    db: &DatabaseConnection,
    instance_id: Uuid,
    user_id: Uuid,
) -> Result<Option<instances::Model>, sea_orm::DbErr> {
    instances::Entity::find_by_id(instance_id)
        .filter(instances::Column::UserId.eq(user_id))
        .filter(instances::Column::Status.eq(InstanceStatus::Running))
        .one(db)
        .await
}

pub async fn list_running(
    db: &DatabaseConnection,
) -> Result<Vec<instances::Model>, sea_orm::DbErr> {
    instances::Entity::find()
        .filter(instances::Column::Status.eq(InstanceStatus::Running))
        .all(db)
        .await
}

pub async fn set_status(
    db: &DatabaseConnection,
    instance: instances::Model,
    status: InstanceStatus,
) -> Result<instances::Model, sea_orm::DbErr> {
    let mut active = instance.into_active_model();
    active.status = Set(status);
    active.updated_at = Set(chrono::Utc::now().into());
    active.update(db).await
}
