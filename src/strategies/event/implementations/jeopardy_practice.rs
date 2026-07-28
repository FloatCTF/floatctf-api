use crate::{
    api::prelude::*,
    db::WebDb,
    entity::{challenges, events, instances, sea_orm_active_enums::InstanceStatus, users},
    modules::event::jeopardy_practice::JeopardyPracticeServices,
    strategies::event::{common, scoreboard::ScoreboardItem, trait_def::*, trend::TrendItem},
};

pub struct JeopardyPractice;

#[async_trait]
impl EventStrategy for JeopardyPractice {
    async fn submit(&self, ctx: &EventContext, sfr: SubmitFlagRequest) -> Result<()> {
        let instance_id = sfr.instance_id.ok_or(anyhow!("no instance_id"))?;
        JeopardyPracticeServices
            .submit_flag(
                ctx.db.get_ref(),
                ctx.docker.get_ref(),
                &ctx.user,
                instance_id,
                &sfr.flag,
            )
            .await
    }

    async fn get_instance_by_challenge_id(
        &self,
        _ctx: &EventContext,
        _challenge_id: Uuid,
    ) -> Result<instances::Model> {
        Err(anyhow!("no need to implement"))
    }

    async fn get_instances(&self, _ctx: &EventContext) -> Result<Vec<EventInstanceResult>> {
        Err(anyhow!("no need to implement"))
    }

    async fn launch_instance(
        &self,
        ctx: &EventContext,
        challenge_id: Uuid,
    ) -> Result<instances::Model> {
        let db = ctx.db.get_ref();
        let user = ctx.user.clone();

        let running_instances_count = instances::Entity::find()
            .filter(
                instances::Column::Status
                    .eq(InstanceStatus::Running)
                    .and(instances::Column::UserId.eq(user.id))
                    .and(instances::Column::Ref.eq("JeopardyPractice")),
            )
            .count(db)
            .await?;

        if running_instances_count >= 1 {
            return Err(anyhow!(
                "you can only launch {} instances at the same time in practice mode",
                1
            ));
        }

        if let Some(running_instance) = instances::Entity::find()
            .filter(
                instances::Column::Status
                    .eq(InstanceStatus::Running)
                    .and(instances::Column::ChallengeId.eq(challenge_id))
                    .and(instances::Column::UserId.eq(user.id)),
            )
            .one(db)
            .await?
        {
            return Ok(running_instance);
        }

        let identifier = {
            let user_id_prefix = common::get_uuid_prefix(&user.id);
            let challenge_id_prefix = common::get_uuid_prefix(&challenge_id);
            format!("JP-{}-{}", user_id_prefix, challenge_id_prefix)
        };

        common::launch_instance(
            &ctx.db,
            &ctx.docker,
            challenge_id,
            identifier,
            user.id,
            "JeopardyPractice".into(),
            None,
        )
        .await
        .map_err(|e| anyhow!(e.to_string()))
    }

    async fn get_scoreboard(
        &self,
        _db: &WebDb,
        _event: &events::Model,
    ) -> Result<Vec<ScoreboardItem>> {
        Err(anyhow!("event type not supported"))
    }

    async fn get_trend(&self, _db: &WebDb, _event: &events::Model) -> Result<Vec<TrendItem>> {
        Err(anyhow!("event type not supported"))
    }

    async fn challenge_solve_status(
        &self,
        _db: &WebDb,
        _event: &events::Model,
        _user: &users::Model,
        _challenge_id: Uuid,
    ) -> Result<(bool, u64)> {
        Err(anyhow!("event type not supported"))
    }

    async fn own_writeup_file_url(
        &self,
        _db: &WebDb,
        _event: &events::Model,
        _user: &users::Model,
    ) -> Result<Option<String>> {
        Ok(None)
    }
}
