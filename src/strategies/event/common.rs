pub use crate::api::prelude::*;

pub use anyhow::{Context, Result, anyhow};

use chrono::Utc;
use fcmc::ChallengeMeta;

use crate::{
    db::{WebDb, WebDocker},
    entity::{challenges, instances, sea_orm_active_enums::InstanceStatus, users},
};

/// InstanceLifecycle: launch / destroy / scheduled expire live here (fcmc is docker adapter).

pub async fn launch_instance(
    db: &WebDb,
    docker: &WebDocker,
    challenge_id: Uuid,
    identifier: String,
    user_id: Uuid,
    r#ref: String,
    flag_prefix: Option<String>,
) -> anyhow::Result<instances::Model> {
    // challenge 查询 & meta 解析
    let challenge = challenges::Entity::find_by_id(challenge_id)
        .one(db.get_ref())
        .await?
        .ok_or(anyhow!("no such challenge: {}", challenge_id))?;

    let cm = ChallengeMeta::from_toml_str(&challenge.toml_str)
        .context("failed to parse challenge toml_str")?;

    let flag = if cm.flag.value.is_empty() {
        gen_flag(&db, flag_prefix).await
    } else {
        cm.flag.value.clone()
    };

    let node_ip = get_setting(&db, "NODE_IP").await?;
    let http_prefix = get_setting(&db, "HTTP_PREFIX").await?;

    //  这里的逻辑是 如果是web 就返回url, 如果是pwn 就返回nc, 如果是misc 就返回description

    //  是根据 有无docker 来判断 而不仅仅是类型, 比如AI题目我可能暂时放到 Misc里
    let content = match &cm.docker {
        Some(d) => match d.is_nc {
            Some(true) => {
                let port = cm
                    .create_and_start(docker, &identifier, &flag)
                    .await
                    .map_err(|e| anyhow!("{}", e))?;
                format!("nc {} {}", node_ip, port)
            }
            _ => {
                let port = cm
                    .create_and_start(docker, &identifier, &flag)
                    .await
                    .map_err(|e| anyhow!("{}", e))?;
                let url = format!("{}{}:{}", http_prefix, node_ip, port);
                format!(
                    "<a href=\"{url}\" target=\"_blank\" rel=\"noopener noreferrer\" download >{url}</a>",
                )
            }
        },
        None => "".into(),
    };

    let delay = get_setting(&db, "INSTANCE_DESTROY_DELAY")
        .await?
        .parse::<i64>()?;

    let destroy_at = Utc::now() + chrono::Duration::minutes(delay);
    let new_instance = instances::ActiveModel {
        status: Set(InstanceStatus::Running),
        flag: Set(flag),
        content: Set(content.into()),
        user_id: Set(user_id),
        challenge_id: Set(challenge_id.into()),
        r#ref: Set(r#ref),
        destroy_at: Set(destroy_at.clone().into()),
        identifier: Set(identifier),
        ..Default::default()
    };

    let mut res = new_instance.insert(db.get_ref()).await?;
    res.flag.clear();

    // 添加自动销毁
    let d_db = db.clone();
    let d_docker = docker.clone();
    let d_id = res.id;
    let d_user = users::Entity::find_by_id(user_id)
        .one(db.get_ref())
        .await?
        .unwrap();

    actix_web::rt::spawn(async move {
        let now = Utc::now();
        let delay = (destroy_at - now).to_std();
        match delay {
            Ok(d) => {
                actix_web::rt::time::sleep(d).await;
                if let Err(e) = destroy_instance(&d_db, &d_docker, d_id, &d_user).await {
                    tracing::error!("[@destroy_auto]{}", e)
                }
            }
            Err(e) => {
                tracing::error!("[@destroy_auto]{}", e)
            }
        }
    });

    Ok(res)
}

/// Destroy a user-owned running instance via `InstanceService`.
///
/// Order is always: stop/remove runtime first, then mark Completed.
/// Docker failures leave the row as Failed for scheduler retry (no silent DB-first delete).
/// Missing / already-completed instances are a no-op (HTTP DELETE + auto-destroy).
pub async fn destroy_instance(
    db: &WebDb,
    docker: &WebDocker,
    id: Uuid,
    user: &users::Model,
) -> Result<()> {
    let service = crate::modules::instances::InstanceService::with_docker(
        db.get_ref().clone(),
        docker.get_ref().clone(),
    );
    service.destroy_owned(id, user.id).await?;
    Ok(())
}

pub use super::dynamic_score::calculate_next_dynamic_score;

pub fn get_uuid_prefix(uuid: &Uuid) -> String {
    let uuid_str = uuid.to_string();
    uuid_str.split('-').next().unwrap_or("").to_string()
}

pub async fn gen_flag(db: &WebDb, flag_prefix: Option<String>) -> String {
    let unique_value = Uuid::new_v4();

    let prefix = match flag_prefix {
        Some(prefix) => prefix,
        None => get_setting(db, "FLAG_PREFIX")
            .await
            .unwrap_or("flag".into()),
    };

    format!("{}{{{}}}", prefix, unique_value)
}
