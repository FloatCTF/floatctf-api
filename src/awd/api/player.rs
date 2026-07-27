//! AWD player-facing API handlers.

use actix_web::{web, HttpResponse};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::{
    api::{UniError, UniResponse, UniResult},
    auth::UserJwtGuard,
    awd::{
        AwdError,
        repo::{gamebox_repo, score_repo, event_repo, round_repo},
        service::{flag_service, submission_service, score_service, gamebox_service},
    },
    entity::event_team_members,
    prelude::*,
};

use super::dto::*;

use actix_web::{get, post};

/// GET /api/awd/events/{event_id}/gameboxes
#[get("/awd/events/{event_id}/gameboxes")]
pub async fn get_my_gameboxes(
    user: UserJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<Vec<GameBoxResponse>> {
    let event_id = path.into_inner();
    let user = user.into_inner();

    // Find user's team for this event
    let membership = event_team_members::Entity::find()
        .filter(event_team_members::Column::EventId.eq(event_id))
        .filter(event_team_members::Column::UserId.eq(user.id))
        .one(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("You are not in a team for this event".into()))?;

    let instances = gamebox_repo::find_instances_by_team(ctx.db.get_ref(), event_id, membership.team_id)
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;

    let response: Vec<GameBoxResponse> = instances
        .into_iter()
        .map(|i| GameBoxResponse {
            id: i.id,
            team_id: i.team_id,
            template_id: i.template_id,
            status: format!("{:?}", i.status).to_lowercase(),
            gamebox_ip: i.gamebox_ip,
            container_name: i.container_name,
            health_status: i.health_status,
        })
        .collect();

    UniResponse::ok(response.into()).into()
}

/// POST /api/awd/events/{event_id}/gameboxes/{instance_id}/reset
#[post("/awd/events/{event_id}/gameboxes/{instance_id}/reset")]
pub async fn reset_my_gamebox(
    user: UserJwtGuard,
    ctx: ReqCtx,
    path: web::Path<(Uuid, Uuid)>,
) -> UniResult<()> {
    let (event_id, instance_id) = path.into_inner();
    let user = user.into_inner();

    // Find user's team
    let membership = event_team_members::Entity::find()
        .filter(event_team_members::Column::EventId.eq(event_id))
        .filter(event_team_members::Column::UserId.eq(user.id))
        .one(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("You are not in a team for this event".into()))?;

    gamebox_service::reset_gamebox(
        ctx.db.get_ref(),
        event_id,
        instance_id,
        membership.team_id,
        user.id,
        false, // player reset may cost a free reset or penalty
    )
    .await
    .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;

    UniResponse::ok_none().into()
}

/// POST /api/awd/events/{event_id}/submissions
#[post("/awd/events/{event_id}/submissions")]
pub async fn submit_flag(
    user: UserJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
    body: web::Json<SubmitFlagRequest>,
) -> UniResult<SubmissionResponse> {
    let event_id = path.into_inner();
    let user = user.into_inner();

    // Find user's team
    let membership = event_team_members::Entity::find()
        .filter(event_team_members::Column::EventId.eq(event_id))
        .filter(event_team_members::Column::UserId.eq(user.id))
        .one(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("You are not in a team for this event".into()))?;

    let attacker_team_id = membership.team_id;

    // Validate the submission
    let (flag_issue_id, victim_team_id, gamebox_instance_id) =
        flag_service::validate_submission(
            ctx.db.get_ref(),
            event_id,
            &body.flag,
            attacker_team_id,
            user.id,
        )
        .await
        .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;

    // Get active round
    let round = round_repo::find_active_round(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("No active round".into()))?;

    // Get template from instance for scoring config
    let instance = gamebox_repo::find_instance_by_id(ctx.db.get_ref(), gamebox_instance_id)
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .unwrap();

    // Get template for scoring values
    use crate::entity::awd_gamebox_templates;
    let template = awd_gamebox_templates::Entity::find_by_id(instance.template_id)
        .one(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("Template not found".into()))?;

    // Process the submission
    let result = submission_service::process_submission(
        ctx.db.get_ref(),
        event_id,
        round.id,
        flag_issue_id,
        attacker_team_id,
        victim_team_id,
        gamebox_instance_id,
        user.id,
        template.break_points,
        template.loss_points,
        template.first_bonus,
        template.id,
    )
    .await
    .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;

    UniResponse::ok(SubmissionResponse {
        success: true,
        attack_score: result.attack_score_delta,
        victim_loss: result.victim_loss_delta,
        first_bonus: result.first_bonus_delta,
        was_first_blood: result.was_first_blood,
    }
    .into())
    .into()
}

/// GET /api/awd/events/{event_id}/scores
#[get("/awd/events/{event_id}/scores")]
pub async fn get_scores(
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<Vec<super::super::domain::TeamScore>> {
    let event_id = path.into_inner();

    // Get all teams for the event
    use crate::entity::event_teams;
    let teams = event_teams::Entity::find()
        .filter(event_teams::Column::EventId.eq(event_id))
        .all(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;

    let team_info: Vec<(Uuid, String)> = teams
        .into_iter()
        .map(|t| (t.id, t.name))
        .collect();

    let scores = score_service::get_scoreboard(ctx.db.get_ref(), event_id, &team_info)
        .await
        .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;

    UniResponse::ok(scores.into()).into()
}

// ── WireGuard endpoints ──

/// GET /api/awd/events/{event_id}/wireguard/config
#[get("/awd/events/{event_id}/wireguard/config")]
pub async fn get_wireguard_config(
    user: UserJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<super::dto::WireGuardConfigResponse> {
    let event_id = path.into_inner();
    let user = user.into_inner();

    use crate::entity::{awd_events, awd_wireguard_peers, event_team_members};

    // Find user's peer
    let peer = awd_wireguard_peers::Entity::find()
        .filter(awd_wireguard_peers::Column::EventId.eq(event_id))
        .filter(awd_wireguard_peers::Column::UserId.eq(user.id))
        .filter(awd_wireguard_peers::Column::Status.eq(
            crate::entity::sea_orm_active_enums::WgPeerStatus::Active,
        ))
        .one(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("No active WireGuard peer".into()))?;

    // Get event config for server public key and endpoint
    let awd_event = awd_events::Entity::find()
        .filter(awd_events::Column::EventId.eq(event_id))
        .one(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("AWD event not found".into()))?;

    let server_pubkey = awd_event.wg_server_public_key
        .ok_or_else(|| UniError::InternalError("Server public key not configured".into()))?;

    // Decrypt peer private key (placeholder — real impl uses AwdCrypto)
    let peer_privkey = "PLACEHOLDER-DECRYPTED-PRIVATE-KEY";

    // Get gamebox CIDR for AllowedIPs
    let gamebox_cidr = awd_event.gamebox_cidr;

    // Get team's WireGuard subnet
    let membership = event_team_members::Entity::find()
        .filter(event_team_members::Column::EventId.eq(event_id))
        .filter(event_team_members::Column::UserId.eq(user.id))
        .one(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("Not in a team".into()))?;

    use crate::entity::awd_team_networks;
    let team_net = awd_team_networks::Entity::find()
        .filter(awd_team_networks::Column::EventId.eq(event_id))
        .filter(awd_team_networks::Column::TeamId.eq(membership.team_id))
        .one(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("Team network not configured".into()))?;

    // Build .conf using the service
    let config = crate::awd::service::wireguard_service::build_client_config(
        &peer.assigned_ip,
        peer_privkey,
        &server_pubkey,
        &format!("{}:{}", awd_event.wireguard_interface_name, awd_event.wireguard_listen_port),
        awd_event.wireguard_listen_port as u16,
        &gamebox_cidr,
        &team_net.wireguard_subnet,
    );

    UniResponse::ok(super::dto::WireGuardConfigResponse { config }.into()).into()
}
