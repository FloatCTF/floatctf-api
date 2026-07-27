//! AWD admin API handlers.
//!
//! All endpoints require SuperAdmin authentication.

use actix_web::{web, HttpResponse};
use sea_orm::{ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait, QueryFilter, QueryOrder};
use uuid::Uuid;

use crate::{
    api::{UniError, UniResponse, UniResult},
    auth::SuperAdminJwtGuard,
    awd::{
        AwdError,
        domain::AwdEventStatusExt,
        repo::{event_repo, round_repo, gamebox_repo, score_repo, ban_repo},
        service::{event_service, score_service, gamebox_service},
    },
    entity::sea_orm_active_enums::{AwdEventStatus, AwdPhase},
    prelude::*,
};

use super::dto::*;

use actix_web::{get, post, put, delete};

// ── Event Management ──

/// POST /api/admin/awd/events
#[post("/awd/events")]
pub async fn create_awd_event(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    body: web::Json<CreateAwdEventRequest>,
) -> UniResult<Uuid> {
    let b = body.into_inner();

    // Create the awd_events record
    use crate::entity::awd_events;
    let model = awd_events::ActiveModel {
        id: Set(Uuid::new_v4()),
        event_id: Set(b.event_id),
        gamebox_cidr: Set(b.gamebox_cidr),
        wireguard_cidr: Set(b.wireguard_cidr),
        wireguard_interface_name: Set(b.wireguard_interface_name),
        wireguard_listen_port: Set(b.wireguard_listen_port),
        flagserver_ip: Set(b.flagserver_ip),
        judgeserver_ip: Set(b.judgeserver_ip),
        round_duration_secs: Set(b.round_duration_secs),
        event_secret_ciphertext: Set(vec![]), // placeholder — filled by crypto service
        event_secret_nonce: Set(vec![]),
        ..Default::default()
    };

    let inserted = model
        .insert(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;

    UniResponse::ok(inserted.id.into()).into()
}

/// POST /api/admin/awd/events/{event_id}/start
#[post("/awd/events/{event_id}/start")]
pub async fn start_awd_event(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<()> {
    let event_id = path.into_inner();
    event_service::start_event(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;
    UniResponse::ok_none().into()
}

/// POST /api/admin/awd/events/{event_id}/pause
#[post("/awd/events/{event_id}/pause")]
pub async fn pause_awd_event(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<()> {
    let event_id = path.into_inner();
    event_service::pause_event(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;
    UniResponse::ok_none().into()
}

/// POST /api/admin/awd/events/{event_id}/resume
#[post("/awd/events/{event_id}/resume")]
pub async fn resume_awd_event(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<()> {
    let event_id = path.into_inner();
    event_service::resume_event(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;
    UniResponse::ok_none().into()
}

/// POST /api/admin/awd/events/{event_id}/finish
#[post("/awd/events/{event_id}/finish")]
pub async fn finish_awd_event(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<()> {
    let event_id = path.into_inner();
    event_service::finish_event(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;
    UniResponse::ok_none().into()
}

// ── Ban Management ──

/// POST /api/admin/awd/events/{event_id}/teams/{team_id}/ban
#[post("/awd/events/{event_id}/teams/{team_id}/ban")]
pub async fn ban_team(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<(Uuid, Uuid)>,
    body: web::Json<BanTeamRequest>,
) -> UniResult<Uuid> {
    let (event_id, team_id) = path.into_inner();
    let admin_id = _admin.into_inner().id;

    // Find active round for effective_round_id
    let active_round = round_repo::find_active_round(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;

    let ban = ban_repo::create_ban(
        ctx.db.get_ref(),
        event_id,
        team_id,
        body.reason.as_deref(),
        active_round.map(|r| r.id),
        Some(admin_id),
    )
    .await
    .map_err(|e| UniError::DatabaseError(e.to_string()))?;

    UniResponse::ok(ban.id.into()).into()
}

/// DELETE /api/admin/awd/events/{event_id}/teams/{team_id}/ban
#[delete("/awd/events/{event_id}/teams/{team_id}/ban")]
pub async fn unban_team(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<(Uuid, Uuid)>,
) -> UniResult<()> {
    let (event_id, team_id) = path.into_inner();
    let admin_id = _admin.into_inner().id;

    let ban = ban_repo::find_active_ban(ctx.db.get_ref(), event_id, team_id)
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("No active ban found".into()))?;

    // Find next round for effective unban
    let latest = round_repo::find_latest_round(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;

    if let Some(round) = latest {
        ban_repo::request_unban(ctx.db.get_ref(), ban.id, round.id)
            .await
            .map_err(|e| UniError::DatabaseError(e.to_string()))?;
    }

    // For MVP: complete unban immediately
    ban_repo::complete_unban(ctx.db.get_ref(), ban.id, Some(admin_id))
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;

    UniResponse::ok_none().into()
}

// ── Score Adjustment ──

/// POST /api/admin/awd/events/{event_id}/score/adjust
#[post("/awd/events/{event_id}/score/adjust")]
pub async fn adjust_score(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
    body: web::Json<ScoreAdjustRequest>,
) -> UniResult<()> {
    let event_id = path.into_inner();
    let admin_id = _admin.into_inner().id;

    score_service::record_adjustment(
        ctx.db.get_ref(),
        event_id,
        body.team_id,
        body.delta,
        &body.reason,
        admin_id,
    )
    .await
    .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;

    UniResponse::ok_none().into()
}

// ── GameBox Management ──

/// POST /api/admin/awd/events/{event_id}/gameboxes/{instance_id}/reset
#[post("/awd/events/{event_id}/gameboxes/{instance_id}/reset")]
pub async fn admin_reset_gamebox(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<(Uuid, Uuid)>,
) -> UniResult<()> {
    let (event_id, instance_id) = path.into_inner();

    let instance = gamebox_repo::find_instance_by_id(ctx.db.get_ref(), instance_id)
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("Instance not found".into()))?;

    // Admin reset is always free
    gamebox_service::reset_gamebox(
        ctx.db.get_ref(),
        event_id,
        instance_id,
        instance.team_id,
        Uuid::nil(), // system action
        true,        // free reset
    )
    .await
    .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;

    UniResponse::ok_none().into()
}

// ── Deployment ──

/// POST /api/admin/awd/events/{event_id}/deploy
#[post("/awd/events/{event_id}/deploy")]
pub async fn deploy_awd_event(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<()> {
    let event_id = path.into_inner();
    crate::awd::service::deploy_service::deploy_event(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;
    UniResponse::ok_none().into()
}

/// GET /api/admin/awd/events/{event_id}/scores
#[get("/awd/events/{event_id}/scores")]
pub async fn get_event_scores(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<Vec<crate::awd::domain::TeamScore>> {
    let event_id = path.into_inner();

    use crate::entity::event_teams;
    let teams = event_teams::Entity::find()
        .filter(event_teams::Column::EventId.eq(event_id))
        .all(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;

    let team_info: Vec<(uuid::Uuid, String)> = teams
        .into_iter()
        .map(|t| (t.id, t.name))
        .collect();

    let scores = crate::awd::service::score_service::get_scoreboard(
        ctx.db.get_ref(),
        event_id,
        &team_info,
    )
    .await
    .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;

    UniResponse::ok(scores.into()).into()
}

// ── Precheck ──

/// POST /api/admin/awd/events/{event_id}/precheck
#[post("/awd/events/{event_id}/precheck")]
pub async fn run_precheck(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<Uuid> {
    let event_id = path.into_inner();
    let run_id = crate::awd::service::precheck_service::run_precheck(
        ctx.db.get_ref(),
        event_id,
        "manual",
    )
    .await
    .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;
    UniResponse::ok(run_id.into()).into()
}

// ── Reset (admin) ──

/// POST /api/admin/awd/events/{event_id}/gameboxes/{instance_id}/reset
#[post("/awd/events/{event_id}/gameboxes/{instance_id}/reset")]
pub async fn admin_reset_gamebox_v2(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<(Uuid, Uuid)>,
) -> UniResult<()> {
    let (event_id, instance_id) = path.into_inner();
    crate::awd::service::reset_service::execute_reset(
        ctx.db.get_ref(),
        crate::awd::service::reset_service::ResetContext {
            event_id,
            instance_id,
            team_id: uuid::Uuid::nil(),
            requested_by: uuid::Uuid::nil(),
            is_free: true,
        },
    )
    .await
    .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;
    UniResponse::ok_none().into()
}

// ── Missing admin endpoints from plan ──

/// GET /api/admin/awd/events/{event_id}/prechecks
#[get("/awd/events/{event_id}/prechecks")]
pub async fn get_prechecks(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<Vec<crate::entity::awd_precheck_runs::Model>> {
    let event_id = path.into_inner();
    let runs = crate::entity::awd_precheck_runs::Entity::find()
        .filter(crate::entity::awd_precheck_runs::Column::EventId.eq(event_id))
        .order_by_desc(crate::entity::awd_precheck_runs::Column::StartedAt)
        .all(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;
    UniResponse::ok(runs.into()).into()
}

/// GET /api/admin/awd/events/{event_id}/judge
#[get("/awd/events/{event_id}/judge")]
pub async fn get_judge_batches(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<Vec<crate::entity::awd_judge_batches::Model>> {
    let event_id = path.into_inner();
    let batches = crate::entity::awd_judge_batches::Entity::find()
        .filter(crate::entity::awd_judge_batches::Column::EventId.eq(event_id))
        .order_by_desc(crate::entity::awd_judge_batches::Column::CreatedAt)
        .all(ctx.db.get_ref())
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;
    UniResponse::ok(batches.into()).into()
}

/// POST /api/admin/awd/events/{event_id}/archive
#[post("/awd/events/{event_id}/archive")]
pub async fn archive_event(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<()> {
    let event_id = path.into_inner();
    crate::awd::service::archive_service::archive_event(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e: AwdError| UniError::CustomError(e.to_string()))?;
    UniResponse::ok_none().into()
}

/// POST /api/admin/awd/events/{event_id}/tokens/rotate
#[post("/awd/events/{event_id}/tokens/rotate")]
pub async fn rotate_tokens(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
) -> UniResult<()> {
    let event_id = path.into_inner();
    // Generate new tokens and update DB
    let _new_fs_token = crate::awd::crypto::AwdCrypto::generate_token();
    let _new_js_token = crate::awd::crypto::AwdCrypto::generate_token();
    // TODO: Encrypt with AwdCrypto and store in awd_events
    // For now, just create the rotation audit record
    let rotation = crate::entity::awd_internal_token_rotations::ActiveModel {
        id: Set(Uuid::new_v4()),
        event_id: Set(event_id),
        token_type: Set("all".to_string()),
        ..Default::default()
    };
    rotation.insert(ctx.db.get_ref()).await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;
    UniResponse::ok_none().into()
}

/// PUT /api/admin/awd/events/{event_id}/network
#[put("/awd/events/{event_id}/network")]
pub async fn update_network(
    _admin: SuperAdminJwtGuard,
    ctx: ReqCtx,
    path: web::Path<Uuid>,
    body: web::Json<super::dto::NetworkUpdateRequest>,
) -> UniResult<()> {
    let event_id = path.into_inner();
    let awd_event = event_repo::find_by_event_id(ctx.db.get_ref(), event_id)
        .await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?
        .ok_or_else(|| UniError::NotFound("AWD event not found".into()))?;

    if !awd_event.status.is_configurable() {
        return Err(UniError::CustomError("Cannot update network in current status".into()));
    }

    // Check if network is locked (deployed or later)
    if awd_event.docker_network_id.is_some() {
        return Err(UniError::CustomError("Network is locked after first deployment".into()));
    }

    let mut active: crate::entity::awd_events::ActiveModel = crate::entity::awd_events::ActiveModel {
        id: Set(event_id),
        ..Default::default()
    };

    if let Some(cidr) = &body.gamebox_cidr {
        active.gamebox_cidr = Set(cidr.clone());
    }
    if let Some(cidr) = &body.wireguard_cidr {
        active.wireguard_cidr = Set(cidr.clone());
    }
    if let Some(name) = &body.wireguard_interface_name {
        active.wireguard_interface_name = Set(name.clone());
    }
    if let Some(port) = body.wireguard_listen_port {
        active.wireguard_listen_port = Set(port);
    }
    if let Some(ip) = &body.flagserver_ip {
        active.flagserver_ip = Set(ip.clone());
    }
    if let Some(ip) = &body.judgeserver_ip {
        active.judgeserver_ip = Set(ip.clone());
    }

    // Config change clears verified
    active.verified_at = Set(None);
    active.verified_revision = Set(None);
    active.status = Set(crate::entity::sea_orm_active_enums::AwdEventStatus::Configuring);

    active.update(ctx.db.get_ref()).await
        .map_err(|e| UniError::DatabaseError(e.to_string()))?;

    UniResponse::ok_none().into()
}
