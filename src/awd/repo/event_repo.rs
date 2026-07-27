//! AWD event repository.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait,
    QueryFilter,
};
use uuid::Uuid;

use crate::entity::{awd_events, sea_orm_active_enums::AwdEventStatus};

pub struct EventRepo<'a> {
    pub db: &'a DatabaseConnection,
}

impl<'a> EventRepo<'a> {
    pub fn new(db: &'a DatabaseConnection) -> Self {
        Self { db }
    }
}

pub async fn find_by_event_id(
    db: &DatabaseConnection,
    event_id: Uuid,
) -> Result<Option<awd_events::Model>, sea_orm::DbErr> {
    awd_events::Entity::find()
        .filter(awd_events::Column::EventId.eq(event_id))
        .one(db)
        .await
}

pub async fn find_active_events(
    db: &DatabaseConnection,
) -> Result<Vec<awd_events::Model>, sea_orm::DbErr> {
    awd_events::Entity::find()
        .filter(
            awd_events::Column::Status
                .is_in([AwdEventStatus::Running, AwdEventStatus::Paused]),
        )
        .all(db)
        .await
}

pub async fn update_status(
    db: &DatabaseConnection,
    id: Uuid,
    status: AwdEventStatus,
) -> Result<(), sea_orm::DbErr> {
    let mut active: awd_events::ActiveModel = awd_events::ActiveModel {
        id: Set(id),
        status: Set(status),
        ..Default::default()
    };
    active.update(db).await?;
    Ok(())
}

pub async fn update_phase(
    db: &DatabaseConnection,
    id: Uuid,
    phase: crate::entity::sea_orm_active_enums::AwdPhase,
) -> Result<(), sea_orm::DbErr> {
    let mut active: awd_events::ActiveModel = awd_events::ActiveModel {
        id: Set(id),
        phase: Set(phase),
        ..Default::default()
    };
    active.update(db).await?;
    Ok(())
}

pub async fn mark_verified(
    db: &DatabaseConnection,
    id: Uuid,
    revision: &str,
) -> Result<(), sea_orm::DbErr> {
    use chrono::Utc;
    let mut active: awd_events::ActiveModel = awd_events::ActiveModel {
        id: Set(id),
        verified_at: Set(Some(Utc::now().into())),
        verified_revision: Set(Some(revision.to_string())),
        status: Set(AwdEventStatus::Verified),
        ..Default::default()
    };
    active.update(db).await?;
    Ok(())
}

pub async fn clear_verified(
    db: &DatabaseConnection,
    id: Uuid,
) -> Result<(), sea_orm::DbErr> {
    let mut active: awd_events::ActiveModel = awd_events::ActiveModel {
        id: Set(id),
        verified_at: Set(None),
        verified_revision: Set(None),
        status: Set(AwdEventStatus::Configuring),
        ..Default::default()
    };
    active.update(db).await?;
    Ok(())
}
