use aws_sdk_s3::primitives::ByteStream;

use actix_multipart::form::{MultipartForm, tempfile::TempFile};

use crate::api::dto::{WeaponsDto, map_dto_vec};
use crate::{
    api::{admin::dto::DeleteItemsRequest, prelude::*},
    entity::weapons,
    prelude::*,
};

/// GET /api/admin/weapons
#[get("")]
pub async fn get_weapons(_user: SuperAdminJwtGuard, ctx: ReqCtx) -> UniResult<Vec<WeaponsDto>> {
    let weapons = weapons::Entity::find()
        .order_by_desc(weapons::Column::UpdatedAt)
        .all(ctx.db.get_ref())
        .await?;
    UniResponse::ok(Some(map_dto_vec(weapons))).into()
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateWeaponRequest {
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub has_file: bool,
    pub file_url: String,
    pub download_count: i64,
}

/// POST /api/admin/weapons
#[post("")]
pub async fn create_weapon(
    user: SuperAdminJwtGuard,
    ctx: ReqCtx,
    cwr: Json<CreateWeaponRequest>,
) -> UniResult<WeaponsDto> {
    let user = user.into_inner();
    let cwr = cwr.into_inner();

    let weapon = weapons::ActiveModel {
        name: Set(cwr.name),
        category: Set(cwr.category),
        description: Set(cwr.description),
        has_file: Set(cwr.has_file),
        file_url: Set(cwr.file_url),
        download_count: Set(cwr.download_count.into()),
        ..Default::default()
    };
    let weapon = weapon.insert(ctx.db.get_ref()).await?;

    ctx.log
        .add_log(
            "INFO",
            "WEAPONS",
            "CREATE",
            format!("{} 创建武器: {}", user.username, weapon.name).as_str(),
            json!({"name": weapon.name, "category": weapon.category}),
            None,
            user.id.into(),
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok(Some(weapon.into())).into()
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PatchWeaponRequest {
    pub name: Option<String>,
    pub category: Option<String>,
    pub description: Option<String>,
    pub has_file: Option<bool>,
    pub file_url: Option<String>,
    pub download_count: Option<i64>,
}

/// PATCH /api/admin/weapons/{weapon_id}
#[patch("/{weapon_id}")]
pub async fn patch_weapon(
    user: SuperAdminJwtGuard,
    ctx: ReqCtx,
    weapon_id: Path<Uuid>,
    pwr: Json<PatchWeaponRequest>,
) -> UniResult<WeaponsDto> {
    let user = user.into_inner();
    let weapon_id = weapon_id.into_inner();
    let pwr = pwr.into_inner();

    let mut weapon = weapons::Entity::find_by_id(weapon_id)
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound(format!(
            "Weapon {} not exist",
            weapon_id
        )))?
        .into_active_model();

    if let Some(name) = pwr.name {
        weapon.name = Set(name);
    }
    if let Some(category) = pwr.category {
        weapon.category = Set(category);
    }
    if let Some(description) = pwr.description {
        weapon.description = Set(description.into());
    }
    if let Some(has_file) = pwr.has_file {
        weapon.has_file = Set(has_file);
    }
    if let Some(file_url) = pwr.file_url {
        weapon.file_url = Set(file_url);
    }
    if let Some(download_count) = pwr.download_count {
        weapon.download_count = Set(download_count.into());
    }

    let weapon = weapon.update(ctx.db.get_ref()).await?;

    ctx.log
        .add_log(
            "INFO",
            "WEAPONS",
            "UPDATE",
            format!("{} 更新武器: {}", user.username, weapon.name).as_str(),
            json!({"weapon_id": weapon.id}),
            None,
            user.id.into(),
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok(Some(weapon.into())).into()
}

#[delete("")]
pub async fn delete_weapon(
    user: SuperAdminJwtGuard,
    ctx: ReqCtx,
    dir: Json<DeleteItemsRequest>,
) -> UniResult<u64> {
    let user = user.into_inner();
    let dir = dir.into_inner();

    let deleted_count = weapons::Entity::delete_many()
        .filter(weapons::Column::Id.is_in(dir.id_list))
        .exec(ctx.db.get_ref())
        .await?
        .rows_affected;

    ctx.log
        .add_log(
            "INFO",
            "WEAPONS",
            "DELETE",
            format!("{} 删除 {} 个武器", user.username, deleted_count).as_str(),
            json!({"deleted_count": deleted_count}),
            None,
            user.id.into(),
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok(deleted_count.into()).into()
}

#[derive(Debug, MultipartForm)]
pub struct WeaponForm {
    #[multipart(limit = "10240MB")]
    weapon: TempFile,
}
// POST /api/admin/weapons/{weapon_id}/upload
#[post("/{weapon_id}/upload")]
pub async fn upload_weapon(
    user: SuperAdminJwtGuard,
    ctx: ReqCtx,
    weapon_id: Path<Uuid>,
    MultipartForm(form): MultipartForm<WeaponForm>,
) -> UniResult<()> {
    let user = user.into_inner();
    let weapon_id = weapon_id.into_inner();
    let weapon_file = form.weapon;
    let file_name = weapon_file
        .file_name
        .unwrap_or_else(|| weapon_id.to_string());

    let s3_key = format!("weapons/{}", file_name);

    let body = ByteStream::from(
        tokio::fs::read(&weapon_file.file.path())
            .await
            .map_err(|e| UniError::InternalError(format!("Failed to read weapon file: {}", e)))?,
    );

    ctx.rustfs
        .put_object()
        .bucket("floatctf-public")
        .key(&s3_key)
        .body(body)
        .send()
        .await
        .map_err(|e| UniError::InternalError(format!("Failed to upload weapon to S3: {}", e)))?;

    let mut weapon = weapons::Entity::find_by_id(weapon_id)
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound(format!(
            "Weapon {} not exist",
            weapon_id
        )))?
        .into_active_model();
    weapon.has_file = Set(true);
    weapon.file_url = Set(s3_key);
    weapon.update(ctx.db.get_ref()).await?;

    ctx.log
        .add_log(
            "INFO",
            "WEAPONS",
            "UPLOAD",
            format!("{} 上传武器文件: {}", user.username, file_name).as_str(),
            json!({"weapon_id": weapon_id, "file_name": file_name}),
            None,
            user.id.into(),
            Some(&ctx.req),
        )
        .await;

    UniResponse::ok_none().into()
}
