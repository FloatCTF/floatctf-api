use crate::{
    api::{FilterMapping, apply_filters, prelude::*, sea_orm_utils::paginate_query},
    entity::{oob_records, oob_tokens, prelude::*},
    prelude::*,
};

use actix_web::{HttpRequest, route, web::Bytes};
use sea_orm::Condition;

#[derive(Debug, Deserialize, Serialize)]
pub struct CreateOobTokenRequest {
    pub name: Option<String>,
    pub expires_at: Option<chrono::DateTime<chrono::FixedOffset>>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PatchOobTokenRequest {
    pub name: Option<String>,
    pub enabled: Option<bool>,
    pub expires_at: Option<chrono::DateTime<chrono::FixedOffset>>,
}

#[derive(Debug, Deserialize)]
pub struct OobCallbackQuery {
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct OobRecordQuery {
    pub token_id: Option<Uuid>,
    pub offset: Option<u64>,
    pub limit: Option<u64>,
    pub page: Option<u64>,
    pub filter: Option<String>,
}

fn gen_oob_token() -> String {
    format!("oob_{}", Uuid::new_v4().simple())
}

fn build_header_text(req: &HttpRequest) -> String {
    req.headers()
        .iter()
        .map(|(k, v)| format!("{}: {}", k.as_str(), v.to_str().unwrap_or("<non-utf8>")))
        .collect::<Vec<_>>()
        .join("\r\n")
}

fn query_without_token(req: &HttpRequest) -> Option<String> {
    let query = req.query_string();
    if query.is_empty() {
        return None;
    }

    let query = query
        .split('&')
        .filter(|item| !item.starts_with("token="))
        .collect::<Vec<_>>()
        .join("&");

    if query.is_empty() { None } else { Some(query) }
}

fn request_ip(req: &HttpRequest) -> Option<String> {
    req.connection_info()
        .realip_remote_addr()
        .map(|s| s.to_string())
        .or_else(|| req.peer_addr().map(|addr| addr.ip().to_string()))
}

async fn insert_oob_record(
    ctx: ReqCtx,
    req: HttpRequest,
    query: Query<OobCallbackQuery>,
    body: Bytes,
) -> UniResult<()> {
    let token = OobTokens::find()
        .filter(oob_tokens::Column::Token.eq(query.token.clone()))
        .filter(oob_tokens::Column::Enabled.eq(true))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("oob token not found".to_string()))?;

    if token
        .expires_at
        .is_some_and(|expires_at| expires_at <= Utc::now())
    {
        return UniError::AuthError.into();
    }

    let user_agent = req
        .headers()
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    oob_records::ActiveModel {
        user_id: Set(token.user_id),
        token_id: Set(token.id),
        method: Set(req.method().to_string()),
        path: Set(req.path().to_string()),
        query: Set(query_without_token(&req)),
        ip_address: Set(request_ip(&req)),
        user_agent: Set(user_agent),
        headers: Set(build_header_text(&req)),
        body: Set(String::from_utf8_lossy(&body).to_string()),
        ..Default::default()
    }
    .insert(ctx.db.get_ref())
    .await?;

    let mut active_token = token.into_active_model();
    active_token.last_used_at = Set(Some(Utc::now().into()));
    active_token.updated_at = Set(Utc::now().into());
    active_token.update(ctx.db.get_ref()).await?;

    UniResponse::ok_none().into()
}

/// GET/POST/PUT/PATCH/DELETE /api/service/oob?token=xxx
#[route(
    "/oob",
    method = "GET",
    method = "POST",
    method = "PUT",
    method = "PATCH",
    method = "DELETE"
)]
pub async fn collect_oob(
    ctx: ReqCtx,
    req: HttpRequest,
    query: Query<OobCallbackQuery>,
    body: Bytes,
) -> UniResult<()> {
    insert_oob_record(ctx, req, query, body).await
}

/// GET/POST/PUT/PATCH/DELETE /api/service/oob/{path}?token=xxx
#[route(
    "/oob/{_:.*}",
    method = "GET",
    method = "POST",
    method = "PUT",
    method = "PATCH",
    method = "DELETE"
)]
pub async fn collect_oob_path(
    ctx: ReqCtx,
    req: HttpRequest,
    query: Query<OobCallbackQuery>,
    body: Bytes,
) -> UniResult<()> {
    insert_oob_record(ctx, req, query, body).await
}

/// POST /api/oob/tokens
#[post("/tokens")]
pub async fn create_oob_token(
    user: UserJwtGuard,
    ctx: ReqCtx,
    req: Json<CreateOobTokenRequest>,
) -> UniResult<oob_tokens::Model> {
    let user = user.into_inner();
    let req = req.into_inner();

    let mut last_err = None;
    for _ in 0..5 {
        let token = oob_tokens::ActiveModel {
            user_id: Set(user.id),
            name: Set(req.name.clone()),
            token: Set(gen_oob_token()),
            expires_at: Set(req.expires_at),
            ..Default::default()
        };

        match token.insert(ctx.db.get_ref()).await {
            Ok(token) => return UniResponse::ok(token.into()).into(),
            Err(err) => last_err = Some(err),
        }
    }

    Err(UniError::DatabaseError(
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "failed to create oob token".to_string()),
    ))
}

/// GET /api/oob/tokens
#[get("/tokens")]
pub async fn get_oob_tokens(
    user: UserJwtGuard,
    ctx: ReqCtx,
    query_params: Query<QueryParams>,
) -> UniResult<Vec<oob_tokens::Model>> {
    let user = user.into_inner();
    let mut query_params = query_params.into_inner();

    let mappings = [
        FilterMapping {
            key: "id",
            column: Box::new(|v| {
                Condition::all()
                    .add(oob_tokens::Column::Id.eq(Uuid::parse_str(v).unwrap_or_default()))
            }),
        },
        FilterMapping {
            key: "name",
            column: Box::new(|v| Condition::all().add(oob_tokens::Column::Name.contains(v))),
        },
        FilterMapping {
            key: "token",
            column: Box::new(|v| Condition::all().add(oob_tokens::Column::Token.contains(v))),
        },
    ];

    let stmt = apply_filters(OobTokens::find(), query_params.filter.clone(), &mappings)
        .filter(oob_tokens::Column::UserId.eq(user.id))
        .order_by_desc(oob_tokens::Column::CreatedAt);

    let (items, total_items) =
        if let (Some(limit), Some(page)) = (query_params.limit, query_params.page) {
            paginate_query(stmt, ctx.db.get_ref(), limit, page).await?
        } else {
            let items = stmt.all(ctx.db.get_ref()).await?;
            let total = items.len();
            (items, total)
        };

    query_params.total = Some(total_items);
    UniResponse::ok_meta(items.into(), query_params.into()).into()
}

/// PATCH /api/oob/tokens/{token_id}
#[patch("/tokens/{token_id}")]
pub async fn patch_oob_token(
    user: UserJwtGuard,
    ctx: ReqCtx,
    token_id: Path<Uuid>,
    req: Json<PatchOobTokenRequest>,
) -> UniResult<oob_tokens::Model> {
    let user = user.into_inner();
    let token_id = token_id.into_inner();
    let req = req.into_inner();

    let token = OobTokens::find_by_id(token_id)
        .filter(oob_tokens::Column::UserId.eq(user.id))
        .one(ctx.db.get_ref())
        .await?
        .ok_or(UniError::NotFound("oob token not found".to_string()))?;

    let mut active = token.into_active_model();
    if let Some(name) = req.name {
        active.name = Set(Some(name));
    }
    if let Some(enabled) = req.enabled {
        active.enabled = Set(enabled);
    }
    if let Some(expires_at) = req.expires_at {
        active.expires_at = Set(Some(expires_at));
    }
    active.updated_at = Set(Utc::now().into());

    let token = active.update(ctx.db.get_ref()).await?;
    UniResponse::ok(token.into()).into()
}

/// DELETE /api/oob/tokens/{token_id}
#[delete("/tokens/{token_id}")]
pub async fn delete_oob_token(
    user: UserJwtGuard,
    ctx: ReqCtx,
    token_id: Path<Uuid>,
) -> UniResult<u64> {
    let user = user.into_inner();
    let res = oob_tokens::Entity::delete_many()
        .filter(oob_tokens::Column::Id.eq(token_id.into_inner()))
        .filter(oob_tokens::Column::UserId.eq(user.id))
        .exec(ctx.db.get_ref())
        .await?;

    UniResponse::ok(res.rows_affected.into()).into()
}

/// GET /api/oob/records
#[get("/records")]
pub async fn get_oob_records(
    user: UserJwtGuard,
    ctx: ReqCtx,
    query: Query<OobRecordQuery>,
) -> UniResult<Vec<oob_records::Model>> {
    let user = user.into_inner();
    let query = query.into_inner();
    let mut query_params = QueryParams {
        offset: query.offset,
        limit: query.limit,
        page: query.page,
        filter: query.filter,
        total: None,
    };

    let mappings = [
        FilterMapping {
            key: "id",
            column: Box::new(|v| {
                Condition::all()
                    .add(oob_records::Column::Id.eq(Uuid::parse_str(v).unwrap_or_default()))
            }),
        },
        FilterMapping {
            key: "method",
            column: Box::new(|v| Condition::all().add(oob_records::Column::Method.contains(v))),
        },
        FilterMapping {
            key: "ip",
            column: Box::new(|v| Condition::all().add(oob_records::Column::IpAddress.contains(v))),
        },
        FilterMapping {
            key: "body",
            column: Box::new(|v| Condition::all().add(oob_records::Column::Body.contains(v))),
        },
    ];

    let mut stmt = apply_filters(OobRecords::find(), query_params.filter.clone(), &mappings)
        .filter(oob_records::Column::UserId.eq(user.id));

    if let Some(token_id) = query.token_id {
        stmt = stmt.filter(oob_records::Column::TokenId.eq(token_id));
    }

    let stmt = stmt.order_by_desc(oob_records::Column::CreatedAt);

    let (items, total_items) =
        if let (Some(limit), Some(page)) = (query_params.limit, query_params.page) {
            paginate_query(stmt, ctx.db.get_ref(), limit, page).await?
        } else {
            let items = stmt.all(ctx.db.get_ref()).await?;
            let total = items.len();
            (items, total)
        };

    query_params.total = Some(total_items);
    UniResponse::ok_meta(items.into(), query_params.into()).into()
}

/// DELETE /api/oob/records/{record_id}
#[delete("/records/{record_id}")]
pub async fn delete_oob_record(
    user: UserJwtGuard,
    ctx: ReqCtx,
    record_id: Path<Uuid>,
) -> UniResult<u64> {
    let user = user.into_inner();
    let res = oob_records::Entity::delete_many()
        .filter(oob_records::Column::Id.eq(record_id.into_inner()))
        .filter(oob_records::Column::UserId.eq(user.id))
        .exec(ctx.db.get_ref())
        .await?;

    UniResponse::ok(res.rows_affected.into()).into()
}
