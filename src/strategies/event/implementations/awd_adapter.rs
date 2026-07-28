//! Thin AWD adapter for the generic EventStrategy surface.
//!
//! WireGuard / Judge / rounds stay in `crate::modules::event::awd_team`. Unsupported generic
//! operations return explicit errors — never `todo!()` / panic.

use crate::{
    api::prelude::*,
    db::WebDb,
    entity::{events, instances, users},
    strategies::event::{scoreboard::ScoreboardItem, trait_def::*, trend::TrendItem},
};

pub struct AwdEventAdapter;

fn unsupported(op: &str) -> anyhow::Error {
    anyhow!(
        "UnsupportedForEventType: AWD events do not support '{op}' via the generic Event API; use /api/awd or /api/admin/awd"
    )
}

#[async_trait]
impl EventStrategy for AwdEventAdapter {
    async fn submit(&self, _ctx: &EventContext, _sfr: SubmitFlagRequest) -> Result<()> {
        Err(unsupported("submit flag via /api/submit/flag"))
    }

    async fn get_instance_by_challenge_id(
        &self,
        _ctx: &EventContext,
        _challenge_id: Uuid,
    ) -> Result<instances::Model> {
        Err(unsupported("get_instance_by_challenge_id"))
    }

    async fn get_instances(&self, _ctx: &EventContext) -> Result<Vec<EventInstanceResult>> {
        Err(unsupported("get_instances"))
    }

    async fn launch_instance(
        &self,
        _ctx: &EventContext,
        _challenge_id: Uuid,
    ) -> Result<instances::Model> {
        Err(unsupported("launch_instance"))
    }

    async fn get_scoreboard(
        &self,
        _db: &WebDb,
        _event: &events::Model,
    ) -> Result<Vec<ScoreboardItem>> {
        Err(unsupported("get_scoreboard"))
    }

    async fn get_trend(&self, _db: &WebDb, _event: &events::Model) -> Result<Vec<TrendItem>> {
        Err(unsupported("get_trend"))
    }

    async fn challenge_solve_status(
        &self,
        _db: &WebDb,
        _event: &events::Model,
        _user: &users::Model,
        _challenge_id: Uuid,
    ) -> Result<(bool, u64)> {
        Err(unsupported("challenge_solve_status"))
    }

    async fn own_writeup_file_url(
        &self,
        _db: &WebDb,
        _event: &events::Model,
        _user: &users::Model,
    ) -> Result<Option<String>> {
        Ok(None)
    }

    async fn destroy_instance(&self, _ctx: &EventContext, _instance_id: Uuid) -> Result<()> {
        Err(unsupported("destroy_instance"))
    }
}
