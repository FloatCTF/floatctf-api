use std::str::FromStr;

use sea_orm::Condition;

use crate::{
    api::{
        FilterMapping, apply_filters, prelude::*, service::calculate_next_dynamic_score,
        service::download::generate_presigned_download_url,
    },
    entity::{
        challenges, event_announcements, event_challenge_solves, event_challenges,
        event_team_members, event_teams, event_users, event_writeup, events, instances,
        sea_orm_active_enums::{EventTeamMemberRole, EventType},
        users,
    },
    prelude::*,
    strategies::event,
};
use chrono::{DateTime, FixedOffset};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Serialize, Deserialize)]
pub struct EventTeamMemberResult {
    pub member_name: String,
    pub member: event_team_members::Model,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct EventTeamResult {
    pub team: event_teams::Model,
    pub members: Vec<EventTeamMemberResult>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct EventInfo {
    event: events::Model,
    team_result: Option<EventTeamResult>,
    joined: bool,
}

/// GET /api/events
#[get("")]
pub async fn get_events(
    user: UserJwtGuard,
    ctx: ReqCtx,
    query_params: Query<QueryParams>,
) -> UniResult<Vec<EventInfo>> {
    let user = user.into_inner();
    let query_params = query_params.0;

    let mappings = [
        FilterMapping {
            key: "id",
            column: Box::new(|v| {
                Condition::all()
                    .add(events::Column::Id.eq(Uuid::from_str(&v).unwrap_or(Uuid::nil())))
            }),
        },
        FilterMapping {
            key: "title",
            column: Box::new(|v| Condition::all().add(events::Column::Title.contains(v))),
        },
        FilterMapping {
            key: "type",
            column: Box::new(|v| {
                Condition::all().add(
                    events::Column::Type
                        .eq(serde_json::from_str(v).unwrap_or(EventType::JeopardyPractice)),
                )
            }),
        },
        FilterMapping {
            key: "allow_join",
            column: Box::new(|v| {
                Condition::all()
                    .add(events::Column::AllowJoin.eq(v.parse::<bool>().unwrap_or(false)))
            }),
        },
    ];

    let stmt = events::Entity::find().filter(events::Column::Hidden.eq(false));
    let stmt = apply_filters(stmt, query_params.filter.clone(), &mappings);
    let stmt = stmt.order_by_desc(events::Column::UpdatedAt);

    let events_with_users = stmt
        .find_with_related(event_users::Entity)
        .all(ctx.db.get_ref())
        .await?;

    let mut result = Vec::new();

    for (event, users) in events_with_users {
        let joined = users.iter().any(|u| u.user_id == user.id);

        result.push(EventInfo {
            event,
            joined,
            team_result: None,
        });
    }

    UniResponse::ok(result.into()).into()
}

/// GET /api/events/{event_id}
#[get("/{event_id}")]
pub async fn get_event(user: UserJwtGuard, ctx: ReqCtx, id: Path<Uuid>) -> UniResult<EventInfo> {
    let user = user.into_inner();

    let event = events::Entity::find_by_id(*id)
        .filter(events::Column::Hidden.eq(false))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event not found".to_string()))?;

    let joined = event_users::Entity::find_by_id((*id, user.id))
        .one(ctx.db.get_ref())
        .await?
        .is_some();

    let event_member = event_team_members::Entity::find()
        .filter(event_team_members::Column::EventId.eq(*id))
        .filter(event_team_members::Column::UserId.eq(user.id))
        .find_also_related(event_teams::Entity)
        .one(ctx.db.get_ref())
        .await?;

    let team = event_member.map(|(_, team)| team).flatten();
    match team {
        Some(team) => {
            let members = event_team_members::Entity::find()
                .filter(event_team_members::Column::EventId.eq(*id))
                .filter(event_team_members::Column::TeamId.eq(team.id))
                .find_also_related(users::Entity)
                .all(ctx.db.get_ref())
                .await?;
            let members = members
                .into_iter()
                .map(|(member, user)| EventTeamMemberResult {
                    member_name: user.map(|u| u.nickname).unwrap_or_default(),
                    member,
                })
                .collect();
            let team = EventTeamResult { team, members };
            return UniResponse::ok(
                EventInfo {
                    event,
                    joined,
                    team_result: Some(team),
                }
                .into(),
            )
            .into();
        }
        None => UniResponse::ok(
            EventInfo {
                event,
                joined,
                team_result: None,
            }
            .into(),
        )
        .into(),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EventChallengeResult {
    pub challenge: challenges::Model,
    pub current_points: f64,
    pub solved_count: u64,
    pub solved: bool,
    pub solved_no: u64,
}

/// GET /api/events/{event_id}/challenges
#[get("/{event_id}/challenges")]
pub async fn get_event_challenges(
    user: UserJwtGuard,
    ctx: ReqCtx,
    id: Path<Uuid>,
) -> UniResult<Vec<EventChallengeResult>> {
    let user = user.into_inner();
    let _user = user.clone();

    // team 化
    let event = events::Entity::find_by_id(*id)
        .filter(events::Column::Hidden.eq(false))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event not found".to_string()))?;

    match EventStatus::check(&ctx.db, &event.id).await? {
        EventStatus::NotStarted => {
            return Err(UniError::CustomError("Event is not start".to_string()));
        }
        EventStatus::Ongoing | EventStatus::Ended => {}
    }

    let joined = event_users::Entity::find_by_id((*id, user.id))
        .one(ctx.db.get_ref())
        .await?
        .is_some();

    if !joined {
        return Err(UniError::CustomError("not joined".to_string()));
    }

    let stmt = event
        .find_related(event_challenges::Entity)
        .filter(event_challenges::Column::Hidden.eq(false))
        .find_also_related(challenges::Entity); // join 关联挑战表

    let c_ec = stmt.all(ctx.db.get_ref()).await?;

    let mut result = Vec::new();
    for (event_challenge, challenge) in c_ec {
        if let Some(c) = challenge {
            let solved_count = event_challenge_solves::Entity::find()
                .filter(event_challenge_solves::Column::EventId.eq(*id))
                .filter(event_challenge_solves::Column::ChallengeId.eq(c.id))
                .count(ctx.db.get_ref())
                .await?;

            let strategy = event::EventStrategyFactory::create(&event.r#type);
            let (solved, solved_no) = strategy
                .challenge_solve_status(&ctx.db, &event, &user, c.id)
                .await
                .map_err(|e| UniError::CustomError(format!("{}", e)))?;

            let current_points =
                calculate_next_dynamic_score(&ctx.db, event_challenge.points, solved_count)
                    .await
                    .map_err(|e| {
                        UniError::CustomError(format!("calculate_next_dynamic_score error: {}", e))
                    })?;
            result.push(EventChallengeResult {
                challenge: c,
                current_points,
                solved_count,
                solved,
                solved_no,
            });
        }
    }
    result.sort_by(|a, b| b.challenge.category.cmp(&a.challenge.category));

    UniResponse::ok(result.into()).into()
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EventInstanceResult {
    pub instance: instances::Model,
    pub challenge_name: String,
    pub user_nickname: String,
}
/// GET /api/events/{event_id}/instances
#[get("/{event_id}/instances")]
pub async fn get_event_instances(
    user: UserJwtGuard,
    ctx: ReqCtx,
    id: Path<Uuid>,
) -> UniResult<Vec<EventInstanceResult>> {
    let user = user.into_inner();

    let event = events::Entity::find_by_id(*id)
        .filter(events::Column::Hidden.eq(false))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event not found".to_string()))?;

    let event_ctx = event::EventContextBuilder::new()
        .db(ctx.db.clone())
        .docker(ctx.docker.clone())
        .user(user.clone())
        .event(Some(event))
        .build()
        .await
        .map_err(|e| UniError::CustomError(format!("build event context error: {}", e)))?;

    let strategy = event::EventStrategyFactory::create(&event_ctx.event.r#type);
    let instances = strategy
        .get_instances(&event_ctx)
        .await
        .map_err(|e| UniError::CustomError(format!("get_instances error: {}", e)))?;

    let instances_result = instances
        .into_iter()
        .map(|i| EventInstanceResult {
            instance: i.instance,
            challenge_name: i.challenge_name,
            user_nickname: i.nickname,
        })
        .collect::<Vec<_>>();

    UniResponse::ok(instances_result.into()).into()
}
/// GET /api/events/{event_id}/challenges/{challenge_id}/instance
#[get("/{event_id}/challenges/{challenge_id}/instance")]
pub async fn get_event_challenge_instance(
    user: UserJwtGuard,
    ctx: ReqCtx,
    id: Path<(Uuid, Uuid)>,
) -> UniResult<instances::Model> {
    let user = user.into_inner();
    let (event_id, challenge_id) = id.into_inner();

    let event = events::Entity::find_by_id(event_id)
        .filter(events::Column::Hidden.eq(false))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event not found".to_string()))?;

    let event_ctx = event::EventContextBuilder::new()
        .db(ctx.db.clone())
        .docker(ctx.docker.clone())
        .user(user.clone())
        .event(Some(event))
        .build()
        .await
        .map_err(|e| UniError::CustomError(format!("build event context error: {}", e)))?;

    let strategy = event::EventStrategyFactory::create(&event_ctx.event.r#type);
    let instance = strategy
        .get_instance_by_challenge_id(&event_ctx, challenge_id)
        .await
        .map_err(|e| UniError::CustomError(format!("get_instance_by_challenge_id error: {}", e)))?;

    UniResponse::ok(instance.into()).into()
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateUserTeam {
    pub name: String,
}
/// POST /api/events/{event_id}/team
#[post("/{event_id}/team")]
pub async fn create_team(
    user: UserJwtGuard,
    ctx: ReqCtx,
    id: Path<Uuid>,
    cut: Json<CreateUserTeam>,
) -> UniResult<event_teams::Model> {
    let user = user.into_inner();
    let cut = cut.into_inner();
    let event_id = *id;
    let event = events::Entity::find_by_id(event_id)
        .filter(events::Column::Hidden.eq(false))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event not found".to_string()))?;

    match EventStatus::check(&ctx.db, &event.id).await? {
        EventStatus::Ongoing | EventStatus::Ended => {
            return Err(UniError::CustomError("Event has not yet begun".to_string()));
        }
        EventStatus::NotStarted => {}
    }

    // 判断是否已经加入了团队
    let event_user = event_users::Entity::find_by_id((event_id, user.id))
        .one(ctx.db.get_ref())
        .await?;

    if event_user.is_some() {
        return Err(UniError::CustomError("already joined team".to_string()));
    }

    let team_name = cut.name.clone();
    let team = event_teams::ActiveModel {
        name: Set(cut.name),
        event_id: Set(event_id),
        ..Default::default()
    }
    .insert(ctx.db.get_ref())
    .await?;

    let new_event_user = event_users::ActiveModel {
        event_id: Set(event_id),
        user_id: Set(user.id),
        ..Default::default()
    };
    new_event_user.insert(ctx.db.get_ref()).await?;

    let new_event_team_member = event_team_members::ActiveModel {
        event_id: Set(event_id),
        user_id: Set(user.id),
        team_id: Set(team.id),
        role: Set(EventTeamMemberRole::Captain),
        ..Default::default()
    };
    new_event_team_member.insert(ctx.db.get_ref()).await?;

    ctx.log
        .add_event_log(
            &event,
            "INFO",
            "CREATE_TEAM",
            json!({"team_name": team_name}),
            Some(user.id),
            Some(team.id),
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok(team.into()).into()
}
/// DELETE /api/events/{event_id}/team/{team_id}
#[delete("/{event_id}/team/{team_id}")]
pub async fn quit_team(user: UserJwtGuard, ctx: ReqCtx, id: Path<(Uuid, Uuid)>) -> UniResult<()> {
    let user = user.into_inner();
    let (event_id, team_id) = id.into_inner();
    let team_member = event_team_members::Entity::find_by_id((event_id, team_id, user.id))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("You are not of the team".to_string()))?;

    if team_member.role == EventTeamMemberRole::Captain {
        let team = event_teams::Entity::find_by_id(team_id)
            .one(ctx.db.get_ref())
            .await?
            .ok_or(UniError::NotFound("team not found".to_string()))?;
        team.delete(ctx.db.get_ref()).await?;
    } else {
        team_member.delete(ctx.db.get_ref()).await?;
    }

    let event_user = event_users::Entity::find_by_id((event_id, user.id))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("You are not of the event".to_string()))?;
    event_user.delete(ctx.db.get_ref()).await?;

    ctx.log
        .add_log(
            "INFO",
            "EVENT",
            "QUIT_TEAM",
            format!("退出赛事 {} 的团队 {}", event_id, team_id).as_str(),
            json!({}),
            user.id.into(),
            None,
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok_none().into()
}

/// POST /api/events/{event_id}/team/{team_id}/join
#[post("/{event_id}/team/{team_id}/join")]
pub async fn join_team(user: UserJwtGuard, ctx: ReqCtx, id: Path<(Uuid, Uuid)>) -> UniResult<()> {
    let user = user.into_inner();
    let (event_id, team_id) = id.into_inner();
    let team_member = event_team_members::Entity::find_by_id((event_id, team_id, user.id))
        .one(ctx.db.get_ref())
        .await?;

    if team_member.is_some() {
        return Err(UniError::CustomError("already joined team".to_string()));
    }
    let event_team = event_teams::Entity::find_by_id(team_id)
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("team not found".to_string()))?;

    let new_event_team_member = event_team_members::ActiveModel {
        event_id: Set(event_id),
        user_id: Set(user.id),
        team_id: Set(event_team.id),
        role: Set(EventTeamMemberRole::Member),
        ..Default::default()
    };
    new_event_team_member.insert(ctx.db.get_ref()).await?;

    let new_event_user = event_users::ActiveModel {
        event_id: Set(event_id),
        user_id: Set(user.id),
        ..Default::default()
    };
    new_event_user.insert(ctx.db.get_ref()).await?;

    ctx.log
        .add_log(
            "INFO",
            "EVENT",
            "JOIN_TEAM",
            format!("加入赛事 {} 的团队 {}", event_id, event_team.id).as_str(),
            json!({"team_name": event_team.name}),
            user.id.into(),
            None,
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok_none().into()
}

/// POST /api/events/{event_id}/team/{team_id}/leave
#[post("/{event_id}/team/{team_id}/leave")]
pub async fn leave_team(user: UserJwtGuard, ctx: ReqCtx, id: Path<(Uuid, Uuid)>) -> UniResult<()> {
    let user = user.into_inner();
    let (event_id, team_id) = id.into_inner();
    let team_member = event_team_members::Entity::find_by_id((event_id, team_id, user.id))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("You are not of the team".to_string()))?;

    if team_member.role == EventTeamMemberRole::Captain {
        return Err(UniError::CustomError(
            "Captain can't leave team".to_string(),
        ));
    }

    team_member.delete(ctx.db.get_ref()).await?;

    ctx.log
        .add_log(
            "INFO",
            "EVENT",
            "LEAVE_TEAM",
            format!("离开赛事 {} 的团队 {}", event_id, team_id).as_str(),
            json!({}),
            user.id.into(),
            None,
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok_none().into()
}

/// POST /api/events/{event_id}/join
#[post("/{event_id}/join")]
pub async fn join_event(
    user: UserJwtGuard,
    ctx: ReqCtx,
    id: Path<Uuid>,
) -> UniResult<event_users::Model> {
    let user = user.into_inner();
    let event = events::Entity::find_by_id(*id)
        .filter(events::Column::Hidden.eq(false))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event not found".to_string()))?;

    if event.allow_join == false {
        return Err(UniError::CustomError("event not allow join".to_string()));
    }

    match EventStatus::check(&ctx.db, &event.id).await? {
        EventStatus::Ongoing | EventStatus::Ended => {
            return Err(UniError::CustomError("Event has not yet begun".to_string()));
        }
        EventStatus::NotStarted => {}
    }

    let new_event_user = event_users::ActiveModel {
        event_id: Set(*id),
        user_id: Set(user.id),
        ..Default::default()
    };
    //  event_status 只有在未开始时 可加入 退出

    let user = new_event_user.insert(ctx.db.get_ref()).await?;

    ctx.log
        .add_event_log(
            &event,
            "INFO",
            "JOIN_EVENT",
            json!({}),
            Some(user.user_id),
            None,
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok(user.into()).into()
}

/// DELETE /api/events/{event_id}/leave
#[delete("/{event_id}/leave")]
pub async fn leave_event(user: UserJwtGuard, ctx: ReqCtx, id: Path<Uuid>) -> UniResult<u64> {
    let user = user.into_inner();
    let event = events::Entity::find_by_id(*id)
        .filter(events::Column::Hidden.eq(false))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event not found".to_string()))?;
    if event.allow_join == false {
        return Err(UniError::CustomError("event not allow leave".to_string()));
    }

    match EventStatus::check(&ctx.db, &event.id).await? {
        EventStatus::Ongoing | EventStatus::Ended => {
            return Err(UniError::CustomError("Event has not yet begun".to_string()));
        }
        EventStatus::NotStarted => {}
    }

    let event_user = event_users::Entity::find_by_id((*id, user.id))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event user not found".to_string()))?;

    let event_user = event_user.delete(ctx.db.get_ref()).await?.rows_affected;

    ctx.log
        .add_event_log(
            &event,
            "INFO",
            "LEAVE_EVENT",
            json!({}),
            Some(user.id),
            None,
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok(event_user.into()).into()
}

// Projection types live on the EventStrategy surface; re-export for HTTP layer.
pub use crate::strategies::event::{ScoreboardItem, TrendItem, TrendPoint};

/// Thin adapter: load Event → EventStrategyFactory → get_scoreboard.
pub async fn __get_scoreboard(db: WebDb, event_id: Uuid) -> anyhow::Result<Vec<ScoreboardItem>> {
    let event = events::Entity::find_by_id(event_id)
        .one(db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event not found".to_string()))?;

    let strategy = event::EventStrategyFactory::create(&event.r#type);
    strategy
        .get_scoreboard(&db, &event)
        .await
        .map_err(|e| UniError::CustomError(format!("{}", e)).into())
}

/// Thin adapter: load Event → strategy.get_trend.
pub async fn __get_trend(db: WebDb, event_id: Uuid) -> anyhow::Result<Vec<TrendItem>> {
    let event = events::Entity::find_by_id(event_id)
        .one(db.get_ref())
        .await?
        .ok_or(UniError::NotFound("event not found".to_string()))?;

    let strategy = event::EventStrategyFactory::create(&event.r#type);
    strategy
        .get_trend(&db, &event)
        .await
        .map_err(|e| UniError::CustomError(format!("{}", e)).into())
}

/// GET /api/events/{event_id}/scoreboard
#[get("/{event_id}/scoreboard")]
pub async fn get_scoreboard(
    _user: UserJwtGuard,
    ctx: ReqCtx,
    event_id: Path<Uuid>,
) -> UniResult<Vec<ScoreboardItem>> {
    let event_id = event_id.into_inner();

    let mut scoreboard = __get_scoreboard(ctx.db.clone(), event_id)
        .await
        .map_err(|e| UniError::CustomError(format!("{}", e)))?;

    match EventStatus::check(&ctx.db, &event_id).await? {
        EventStatus::NotStarted => {
            for sb in &mut scoreboard {
                sb.challenges = vec![];
            }
        }
        EventStatus::Ongoing | EventStatus::Ended => {}
    }

    UniResponse::ok(scoreboard.into()).into()
}

/// GET /api/events/{event_id}/trend
#[get("/{event_id}/trend")]
pub async fn get_trend(
    _user: UserJwtGuard,
    ctx: ReqCtx,
    event_id: Path<Uuid>,
) -> UniResult<Vec<TrendItem>> {
    let trend_items = __get_trend(ctx.db, *event_id)
        .await
        .map_err(|e| UniError::CustomError(format!("{}", e)))?;

    UniResponse::ok(trend_items.into()).into()
}

/// GET /api/events/{event_id}/announcements
#[get("/{event_id}/announcements")]
pub async fn get_announcements(
    _user: UserJwtGuard,
    ctx: ReqCtx,
    event_id: Path<Uuid>,
) -> UniResult<Vec<event_announcements::Model>> {
    let announcements = event_announcements::Entity::find()
        .filter(event_announcements::Column::EventId.eq(*event_id))
        .order_by_desc(event_announcements::Column::CreatedAt)
        .all(ctx.db.get_ref())
        .await?;

    UniResponse::ok(announcements.into()).into()
}

#[get("/{event_id}/own_wp")]
pub async fn get_own_wp(
    user: UserJwtGuard,
    ctx: ReqCtx,
    event_id: Path<Uuid>,
) -> UniResult<String> {
    let user = user.into_inner();
    let event = events::Entity::find_by_id(*event_id)
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound(format!("event {} not found", *event_id)))?;

    let strategy = event::EventStrategyFactory::create(&event.r#type);
    let file_url = strategy
        .own_writeup_file_url(&ctx.db, &event, &user)
        .await
        .map_err(|e| UniError::CustomError(format!("{}", e)))?
        .ok_or(UniError::NotFound("Has no wp".into()))?;
    let signed_url = generate_presigned_download_url(
        ctx.rustfs,
        "floatctf-private",
        &file_url,
        5 * 60, // 5 minutes
    )
    .await
    .map_err(|e| UniError::InternalError(format!("Failed to generate signed URL: {}", e)))?;
    UniResponse::ok(Some(signed_url)).into()
}

pub enum EventStatus {
    NotStarted,
    Ongoing,
    Ended,
}

impl EventStatus {
    pub async fn check(db: &WebDb, event_id: &Uuid) -> Result<Self, UniError> {
        let event = events::Entity::find_by_id(*event_id)
            .filter(events::Column::Hidden.eq(false))
            .one(db.get_ref())
            .await?
            .ok_or(UniError::NotFound("event not found".to_string()))?;

        let now = Utc::now(); // 当前 UTC 时间
        if now < event.start_time {
            return Ok(Self::NotStarted);
        } else if now > event.end_time {
            return Ok(Self::Ended);
        } else {
            return Ok(Self::Ongoing);
        }
    }
}
