//! Judge service — batch creation, dispatch to JudgeServer, and callback handling.

use sea_orm::{ActiveModelTrait, ActiveValue::Set, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};
use tracing::info;
use uuid::Uuid;

use crate::awd::{
    AwdError, AwdResult,
    domain::{AwdEventStatusExt, JudgeTaskStatusExt},
    repo::{event_repo, round_repo, judge_repo, gamebox_repo, ban_repo},
};
use crate::entity::{
    awd_events, awd_gamebox_instances, awd_gamebox_templates, awd_judge_batches, awd_judge_tasks,
    awd_team_bans,
    sea_orm_active_enums::{AwdEventStatus, GameboxStatus, JudgeTaskStatus, BanStatus},
};

/// Create a judge batch for a round: one task per (non-banned) team × template.
pub async fn create_batch(
    db: &DatabaseConnection,
    event_id: Uuid,
    round_id: Uuid,
) -> AwdResult<Uuid> {
    // Get event for timeout config
    let awd_event = event_repo::find_by_event_id(db, event_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?
        .ok_or_else(|| AwdError::NotFound("AWD event not found".into()))?;

    // Get all templates
    let templates = awd_gamebox_templates::Entity::find()
        .filter(awd_gamebox_templates::Column::EventId.eq(event_id))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    if templates.is_empty() {
        return Err(AwdError::Validation("No templates for event".into()));
    }

    // Get all teams
    use crate::entity::event_teams;
    let teams = event_teams::Entity::find()
        .filter(event_teams::Column::EventId.eq(event_id))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    // Get banned team IDs
    let bans = awd_team_bans::Entity::find()
        .filter(awd_team_bans::Column::EventId.eq(event_id))
        .filter(awd_team_bans::Column::Status.eq(BanStatus::Active))
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;
    let banned_team_ids: std::collections::HashSet<Uuid> =
        bans.into_iter().map(|b| b.team_id).collect();

    // Get all instances
    let instances = gamebox_repo::find_instances_by_event(db, event_id)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    // Create batch
    let task_count = templates.len() * teams.len();
    let batch = judge_repo::create_batch(db, event_id, round_id, task_count as i32)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    // Create individual tasks
    let timeout = awd_event.judge_default_timeout_secs as u64;
    let deadline = chrono::Utc::now() + chrono::Duration::seconds(timeout as i64 + awd_event.judge_grace_period_secs as i64);

    for team in &teams {
        // Skip banned teams
        if banned_team_ids.contains(&team.id) {
            continue;
        }

        for template in &templates {
            // Find the instance for this team × template
            let instance = instances.iter().find(|i| i.team_id == team.id && i.template_id == template.id);

            let (instance_id, status) = match instance {
                Some(inst) => {
                    // Skip if resetting or not healthy
                    if inst.status == GameboxStatus::Resetting || inst.status == GameboxStatus::Pending {
                        (inst.id, JudgeTaskStatus::SkippedResetting)
                    } else {
                        (inst.id, JudgeTaskStatus::Pending)
                    }
                }
                None => continue, // no instance, skip
            };

            let task = awd_judge_tasks::ActiveModel {
                id: Set(Uuid::new_v4()),
                batch_id: Set(batch.id),
                event_id: Set(event_id),
                round_id: Set(round_id),
                gamebox_instance_id: Set(instance_id),
                template_id: Set(template.id),
                team_id: Set(team.id),
                status: Set(status),
                max_attempts: Set(2),
                deadline_at: Set(deadline.into()),
                callback_idempotency_key: Set(Some(format!(
                    "judge:{}:{}:{}:{}",
                    event_id, round_id, team.id, instance_id
                ))),
                ..Default::default()
            };

            task.insert(db).await
                .map_err(|e| AwdError::Database(e.to_string()))?;
        }
    }

    info!(
        "[Judge] Batch {} created for round {} ({} tasks)",
        batch.id, round_id, task_count
    );

    Ok(batch.id)
}

/// Dispatch a batch to the JudgeServer via HTTP.
pub async fn dispatch_batch(
    _db: &DatabaseConnection,
    _batch_id: Uuid,
    _judgeserver_url: &str,
    _internal_token: &str,
) -> AwdResult<()> {
    // TODO: Build task list from DB, POST to JudgeServer /batch
    // For now, this is a placeholder
    info!("[Judge] Batch {} dispatch placeholder", _batch_id);
    Ok(())
}

/// Count pending tasks for a batch.
pub async fn pending_task_count(
    db: &DatabaseConnection,
    batch_id: Uuid,
) -> AwdResult<i64> {
    let tasks = awd_judge_tasks::Entity::find()
        .filter(awd_judge_tasks::Column::BatchId.eq(batch_id))
        .filter(
            awd_judge_tasks::Column::Status
                .is_in([JudgeTaskStatus::Pending, JudgeTaskStatus::Running]),
        )
        .all(db)
        .await
        .map_err(|e| AwdError::Database(e.to_string()))?;

    Ok(tasks.len() as i64)
}
