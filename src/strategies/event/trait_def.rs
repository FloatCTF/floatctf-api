use anyhow::Context;
pub use anyhow::{Result, anyhow};
pub use async_trait::async_trait;
use chrono::Utc;

use sea_orm::EntityTrait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    db::{WebDb, WebDocker},
    entity::{event_teams, event_users, events, instances, users},
    strategies::event::{scoreboard::ScoreboardItem, trend::TrendItem},
};
pub enum EventStatus {
    NotStarted,
    Ongoing,
    Ended,
}
// 单次请求的ctx对吗
#[derive(Debug)]
pub struct EventContext {
    pub db: WebDb,
    /// Present for launch/destroy/submit paths; may be a placeholder for pure-read builds.
    pub docker: WebDocker,
    pub event: events::Model,
    pub user: users::Model,
    pub team: Option<event_teams::Model>,
}

#[derive(Debug)]
pub struct EventContextBuilder {
    db: Option<WebDb>,
    docker: Option<WebDocker>,
    event: Option<events::Model>,
    user: Option<users::Model>,
    team: Option<event_teams::Model>,
    /// When true, resolve Team from event_team_members for the user+event.
    resolve_team: bool,
}
impl EventContextBuilder {
    /// 新建 builder
    pub fn new() -> Self {
        Self {
            db: None,
            docker: None,
            event: None,
            user: None,
            team: None,
            resolve_team: false,
        }
    }

    pub fn db(mut self, db: WebDb) -> Self {
        self.db = Some(db);
        self
    }

    pub fn docker(mut self, docker: WebDocker) -> Self {
        self.docker = Some(docker);
        self
    }

    pub fn event(mut self, event: Option<events::Model>) -> Self {
        self.event = event;
        self
    }

    pub fn user(mut self, user: users::Model) -> Self {
        self.user = Some(user);
        self
    }

    pub fn team(mut self, team: event_teams::Model) -> Self {
        self.team = Some(team);
        self
    }

    /// Auto-load Team membership for this user in the Event (when present).
    pub fn resolve_team(mut self) -> Self {
        self.resolve_team = true;
        self
    }

    /// 构造 EventContext. Docker is still required for launch/destroy/submit;
    /// pure-read handlers should prefer strategy methods that only take `db` + `event`.
    pub async fn build(self) -> Result<EventContext> {
        let db = self.db.clone().context("db is required")?;
        let user = self.user.context("user is required")?;
        let event = match self.event {
            Some(e) => e,
            None => events::Entity::find_by_id(Uuid::nil())
                .one(db.get_ref())
                .await?
                .ok_or_else(|| anyhow!("Practice Event not found"))?,
        };

        let team = if let Some(t) = self.team {
            Some(t)
        } else if self.resolve_team {
            use sea_orm::{ColumnTrait, QueryFilter};
            if let Some(m) = crate::entity::event_team_members::Entity::find()
                .filter(crate::entity::event_team_members::Column::EventId.eq(event.id))
                .filter(crate::entity::event_team_members::Column::UserId.eq(user.id))
                .one(db.get_ref())
                .await?
            {
                event_teams::Entity::find_by_id(m.team_id)
                    .one(db.get_ref())
                    .await?
            } else {
                None
            }
        } else {
            None
        };

        Ok(EventContext {
            docker: self.docker.context("docker is required")?,
            db,
            user,
            event,
            team,
        })
    }
}

// 专门用于函数，路由处自己定义再传入
#[derive(Debug, Deserialize, Serialize)]
pub struct SubmitFlagRequest {
    // single
    pub instance_id: Option<Uuid>,
    // value
    pub flag: String,
}
// return type
#[derive(Debug, Serialize, Deserialize)]
pub struct EventInstanceResult {
    pub instance: instances::Model,
    pub challenge_name: String,
    pub nickname: String,
}

// 额外默认方法实现
pub trait EventStrategyExt: EventStrategy {
    fn get_event_status(&self, ctx: &EventContext) -> EventStatus {
        let now = Utc::now();
        if now < ctx.event.start_time {
            EventStatus::NotStarted
        } else if now > ctx.event.end_time {
            EventStatus::Ended
        } else {
            EventStatus::Ongoing
        }
    }

    fn should_not_started(&self, ctx: &EventContext) -> Result<()> {
        match self.get_event_status(ctx) {
            EventStatus::NotStarted => Ok(()),
            EventStatus::Ongoing => Err(anyhow!("Event is ongoing")),
            EventStatus::Ended => Err(anyhow!("Event is ended")),
        }
    }

    fn should_ongoing(&self, ctx: &EventContext) -> Result<()> {
        match self.get_event_status(ctx) {
            EventStatus::NotStarted => Err(anyhow!("Event is not started")),
            EventStatus::Ongoing => Ok(()),
            EventStatus::Ended => Err(anyhow!("Event is ended")),
        }
    }

    fn should_ongoing_or_ended(&self, ctx: &EventContext) -> Result<()> {
        match self.get_event_status(ctx) {
            EventStatus::NotStarted => Err(anyhow!("Event is not started")),
            EventStatus::Ongoing | EventStatus::Ended => Ok(()),
        }
    }

    async fn should_user_joined(&self, ctx: &EventContext) -> Result<()> {
        event_users::Entity::find_by_id((ctx.event.id, ctx.user.id))
            .one(ctx.db.get_ref())
            .await?
            .ok_or_else(|| anyhow!("User not joined the event!"))?;
        Ok(())
    }
}

// 专注业务逻辑（EventMode：模式相关投影逐步收拢到此 interface）
#[async_trait]
pub trait EventStrategy: Send + Sync {
    async fn submit(&self, ctx: &EventContext, sfr: SubmitFlagRequest) -> Result<()>;
    async fn get_instance_by_challenge_id(
        &self,
        ctx: &EventContext,
        challenge_id: Uuid,
    ) -> Result<instances::Model>;
    async fn get_instances(&self, ctx: &EventContext) -> Result<Vec<EventInstanceResult>>;
    async fn launch_instance(
        &self,
        ctx: &EventContext,
        challenge_id: Uuid,
    ) -> Result<instances::Model>;

    /// 本场 Event 计分榜投影（不依赖请求 User / Docker）。
    async fn get_scoreboard(
        &self,
        db: &WebDb,
        event: &events::Model,
    ) -> Result<Vec<ScoreboardItem>>;

    /// Score trend projection.
    async fn get_trend(&self, db: &WebDb, event: &events::Model) -> Result<Vec<TrendItem>>;

    /// Whether the current user/team solved this challenge, and solve order (0 if unsolved).
    async fn challenge_solve_status(
        &self,
        db: &WebDb,
        event: &events::Model,
        user: &users::Model,
        challenge_id: Uuid,
    ) -> Result<(bool, u64)>;

    /// EventWriteup file_url for this user (mode-specific ownership), if any.
    async fn own_writeup_file_url(
        &self,
        db: &WebDb,
        event: &events::Model,
        user: &users::Model,
    ) -> Result<Option<String>>;

    /// Destroy an Instance the user is allowed to tear down (default: InstanceLifecycle by user_id).
    async fn destroy_instance(&self, ctx: &EventContext, instance_id: Uuid) -> Result<()> {
        common_destroy(ctx, instance_id).await
    }
}

async fn common_destroy(ctx: &EventContext, instance_id: Uuid) -> Result<()> {
    crate::strategies::event::common::destroy_instance(&ctx.db, &ctx.docker, instance_id, &ctx.user)
        .await
}

// 让所有 EventStrategy 都自动实现扩展 trait
impl<T: EventStrategy + ?Sized> EventStrategyExt for T {}
