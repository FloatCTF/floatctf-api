//! Submission service — handles flag submission, scoring, and duplicate detection.

use sea_orm::DatabaseConnection;
use tracing::info;
use uuid::Uuid;

use crate::awd::{
    AwdError, AwdResult,
    domain::{
        IdempotencyKey,
        score::ScoreEventType,
    },
    repo::{flag_repo, score_repo},
};

/// Result of a successful flag submission.
pub struct SubmissionResult {
    pub attack_score_delta: i64,
    pub victim_loss_delta: i64,
    pub first_bonus_delta: i64,
    pub was_first_blood: bool,
}

/// Process a flag submission atomically:
/// 1. Insert submission record (unique constraint prevents duplicates)
/// 2. Insert attack score event
/// 3. Insert victim loss score event
/// 4. Try first-blood bonus
///
/// All operations use idempotency keys to prevent double-counting.
pub async fn process_submission(
    db: &DatabaseConnection,
    event_id: Uuid,
    round_id: Uuid,
    flag_issue_id: Uuid,
    attacker_team_id: Uuid,
    victim_team_id: Uuid,
    gamebox_instance_id: Uuid,
    submitted_by_user_id: Uuid,
    break_points: i64,
    loss_points: i64,
    first_bonus: i64,
    template_id: Uuid,
) -> AwdResult<SubmissionResult> {
    // 1. Check if this team already submitted for this instance this round
    let already_submitted = flag_repo::has_submission(
        db,
        event_id,
        round_id,
        attacker_team_id,
        gamebox_instance_id,
    )
    .await
    .map_err(|e| AwdError::Database(e.to_string()))?;

    if already_submitted {
        return Err(AwdError::Conflict(
            "Already submitted this flag for this target this round".into(),
        ));
    }

    // 2. Insert submission (unique constraint protects against races)
    flag_repo::create_submission(
        db,
        event_id,
        round_id,
        flag_issue_id,
        attacker_team_id,
        victim_team_id,
        gamebox_instance_id,
        submitted_by_user_id,
    )
    .await
    .map_err(|e| {
        // Check if it's a unique violation (race condition)
        let msg = e.to_string();
        if msg.contains("duplicate") || msg.contains("unique") {
            AwdError::Conflict("Already submitted (concurrent request)".into())
        } else {
            AwdError::Database(msg)
        }
    })?;

    // 3. Insert attack score event
    let attack_key = IdempotencyKey::attack(
        &event_id.to_string(),
        &round_id.to_string(),
        &attacker_team_id.to_string(),
        &gamebox_instance_id.to_string(),
    );

    let attack_event = score_repo::create_score_event(
        db,
        event_id,
        Some(round_id),
        attacker_team_id,
        ScoreEventType::Attack,
        break_points,
        &attack_key,
        Some(victim_team_id),
        Some(gamebox_instance_id),
        None,
        Some("flag capture"),
    )
    .await;

    if let Err(e) = &attack_event {
        let msg = e.to_string();
        if msg.contains("duplicate") || msg.contains("unique") {
            return Err(AwdError::Conflict("Attack already scored".into()));
        }
    }

    attack_event.map_err(|e| AwdError::Database(e.to_string()))?;

    // 4. Insert victim loss score event
    let loss_key = IdempotencyKey::victim_loss(
        &event_id.to_string(),
        &round_id.to_string(),
        &attacker_team_id.to_string(),
        &gamebox_instance_id.to_string(),
    );

    let _loss_event = score_repo::create_score_event(
        db,
        event_id,
        Some(round_id),
        victim_team_id,
        ScoreEventType::VictimLoss,
        -loss_points,
        &loss_key,
        Some(attacker_team_id),
        Some(gamebox_instance_id),
        None,
        Some("flag stolen"),
    )
    .await
    .map_err(|e| {
        // Non-critical if this fails (attack score is the critical one)
        AwdError::Database(format!("Victim loss scoring failed: {}", e))
    })?;

    // 5. Try first-blood bonus (once per template per event)
    let bonus_key = IdempotencyKey::first_bonus(
        &event_id.to_string(),
        &template_id.to_string(),
    );

    let bonus_result = score_repo::create_score_event(
        db,
        event_id,
        Some(round_id),
        attacker_team_id,
        ScoreEventType::FirstBonus,
        first_bonus,
        &bonus_key,
        None,
        None,
        Some(template_id),
        Some("first blood"),
    )
    .await;

    let was_first_blood = match &bonus_result {
        Ok(_) => true,
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("duplicate") || msg.contains("unique") {
                false // already claimed
            } else {
                return Err(AwdError::Database(msg));
            }
        }
    };

    info!(
        "Flag submission: team {} captured flag from team {} (round {}, +{}pts, first_blood={})",
        attacker_team_id, victim_team_id, round_id, break_points, was_first_blood
    );

    Ok(SubmissionResult {
        attack_score_delta: break_points,
        victim_loss_delta: loss_points,
        first_bonus_delta: if was_first_blood { first_bonus } else { 0 },
        was_first_blood,
    })
}
