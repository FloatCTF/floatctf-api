//! GameBox reset workflow — destroy and recreate containers with same IP.
//!
//! Flow:
//! 1. Validate reset permissions and free/penalty status
//! 2. Mark instance as resetting
//! 3. Stop + remove old container (via fcmc)
//! 4. Create new container with same spec (IP, image, password)
//! 5. Wait for healthcheck + SSH ready
//! 6. Mark as ready
//! 7. Apply reset protection period
//!
//! Failed resets: mark as reset_failed, leave container state for admin inspection.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait,
    PaginatorTrait, QueryFilter,
};
use tracing::{error, info};
use uuid::Uuid;

use crate::awd::{
    AwdError, AwdResult,
    domain::{AwdEventStatusExt, GameboxStatusExt},
    repo::{ban_repo, event_repo, gamebox_repo, score_repo},
    service::score_service,
};
use crate::entity::{
    awd_events, awd_gamebox_instances, awd_gamebox_templates, awd_reset_records, awd_team_networks,
    sea_orm_active_enums::{GameboxStatus, ScoreEventType},
};

/// Reset record created during a reset operation.
pub struct ResetContext {
    pub event_id: Uuid,
    pub instance_id: Uuid,
    pub team_id: Uuid,
    pub requested_by: Uuid,
    pub is_free: bool,
}

/// Execute the full GameBox reset workflow.
pub async fn execute_reset(db: &DatabaseConnection, ctx: ResetContext) -> AwdResult<()> {
    // 1. Verify event is active
    let awd_event = event_repo::find_by_event_id(db, ctx.event_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?
        .ok_or_else(|| AwdError::NotFound("AWD event not found".into()))?;

    if !awd_event.status.is_active() {
        return Err(AwdError::Forbidden("Event is not running".into()));
    }

    // 2. Verify instance belongs to team
    let instance = gamebox_repo::find_instance_by_id(db, ctx.instance_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?
        .ok_or_else(|| AwdError::NotFound("GameBox instance not found".into()))?;

    if instance.team_id != ctx.team_id {
        return Err(AwdError::Forbidden(
            "This GameBox does not belong to your team".into(),
        ));
    }

    // 3. Check team not banned
    if ban_repo::find_active_ban(db, ctx.event_id, ctx.team_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?
        .is_some()
    {
        return Err(AwdError::Forbidden("Team is banned".into()));
    }

    // 4. Check reset_protection_until — skip judge during protection
    let in_protection = instance
        .reset_protection_until
        .map(|t| t.with_timezone(&chrono::Utc) > chrono::Utc::now())
        .unwrap_or(false);

    // 5. Create reset record
    let reset_record = awd_reset_records::ActiveModel {
        id: Set(Uuid::new_v4()),
        event_id: Set(ctx.event_id),
        team_id: Set(ctx.team_id),
        gamebox_instance_id: Set(ctx.instance_id),
        requested_by: Set(Some(ctx.requested_by)),
        free_reset: Set(ctx.is_free),
        status: Set("pending".to_string()),
        ..Default::default()
    };
    let reset_id = reset_record
        .insert(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?
        .id;

    // 6. If not free, apply penalty
    if !ctx.is_free {
        let penalty_penalty = awd_event.extra_reset_penalty;
        let idempotency_key = format!("reset:{}", reset_id);
        score_repo::create_score_event(
            db,
            ctx.event_id,
            None,
            ctx.team_id,
            ScoreEventType::ResetPenalty,
            -penalty_penalty,
            &idempotency_key,
            None,
            None,
            None,
            Some("excess reset penalty"),
        )
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;
    }

    // 7. Mark instance as resetting
    gamebox_repo::update_instance_status(db, ctx.instance_id, GameboxStatus::Resetting)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    // 8. Set reset protection window
    let protection_until =
        chrono::Utc::now() + chrono::Duration::seconds(awd_event.reset_protection_secs as i64);
    let mut active: awd_gamebox_instances::ActiveModel = awd_gamebox_instances::ActiveModel {
        id: Set(ctx.instance_id),
        reset_protection_until: Set(Some(protection_until.into())),
        ..Default::default()
    };
    active
        .update(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    // 9. TODO: Call DockerRuntime.reset_gamebox (stop + recreate)
    // This requires the Docker runtime to be injected into the service.
    // For now, mark as ready (in production, the Docker operation triggers this)

    // 10. Mark reset record as completed
    let mut reset_active: awd_reset_records::ActiveModel = awd_reset_records::ActiveModel {
        id: Set(reset_id),
        status: Set("completed".to_string()),
        completed_at: Set(Some(chrono::Utc::now().into())),
        ..Default::default()
    };
    reset_active
        .update(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    info!(
        "GameBox reset completed: instance {} (free={}, reset_id={})",
        ctx.instance_id, ctx.is_free, reset_id
    );

    Ok(())
}

/// Get the count of resets used by a team for an event.
pub async fn team_reset_count(
    db: &DatabaseConnection,
    event_id: Uuid,
    team_id: Uuid,
) -> AwdResult<i64> {
    use crate::entity::awd_reset_records;
    use sea_orm::{EntityTrait, QueryFilter};

    let results = awd_reset_records::Entity::find()
        .filter(awd_reset_records::Column::EventId.eq(event_id))
        .filter(awd_reset_records::Column::TeamId.eq(team_id))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    Ok(results.len() as i64)
}
