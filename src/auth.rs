use crate::api::prelude::*;
use crate::core::secret::Secret;
use crate::entity::{super_admin, users};
use actix_web::FromRequest;
use chrono::{Duration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use std::sync::OnceLock;

/// Process-wide JWT signing secret, installed once from `AppConfig` at startup.
static JWT_SECRET: OnceLock<Secret> = OnceLock::new();

/// Install the JWT secret from typed config (call once during bootstrap).
pub fn configure_jwt_secret(secret: Secret) {
    let _ = JWT_SECRET.set(secret);
}

fn jwt_secret_bytes() -> Vec<u8> {
    if let Some(s) = JWT_SECRET.get() {
        return s.as_bytes().to_vec();
    }
    // Tests / late callers: fall back to env once (not per-request after configure).
    let from_env = std::env::var("SECRET").expect("SECRET must be set in .env file!");
    let secret = Secret::new(from_env);
    let bytes = secret.as_bytes().to_vec();
    let _ = JWT_SECRET.set(secret);
    bytes
}

#[derive(Debug, PartialEq, Clone, Serialize, Deserialize)]
pub enum Role {
    User,
    SuperAdmin,
    ResetAccount,
    AwdJudger,
}

/// Our claims struct, it needs to derive `Serialize` and/or `Deserialize`
#[derive(Debug, Serialize, Deserialize)]
pub struct AuthClaims {
    pub sub: Uuid,
    pub role: Role,
    pub exp: usize,
}

pub fn gen_jwt_token(
    id: Uuid,
    role: Role,
    expire_mins: Option<usize>,
) -> Result<String, jsonwebtoken::errors::Error> {
    let secret = jwt_secret_bytes();

    // 计算过期时间（分钟优先，默认 8 小时）
    let expiration = if let Some(mins) = expire_mins {
        Utc::now()
            .checked_add_signed(Duration::minutes(mins as i64))
            .expect("valid timestamp")
            .timestamp() as usize
    } else {
        Utc::now()
            .checked_add_signed(Duration::hours(8))
            .expect("valid timestamp")
            .timestamp() as usize
    };

    let claims = AuthClaims {
        sub: id,
        role,
        exp: expiration,
    };

    encode(
        &Header::new(Algorithm::HS512),
        &claims,
        &EncodingKey::from_secret(&secret),
    )
}

pub fn validate_jwt(token: String) -> Result<AuthClaims, jsonwebtoken::errors::Error> {
    let secret = jwt_secret_bytes();
    let token_data = decode::<AuthClaims>(
        &token,
        &DecodingKey::from_secret(&secret),
        &Validation::new(Algorithm::HS512),
    )?;

    Ok(token_data.claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_roundtrip_user_role() {
        // SAFETY: tests set SECRET for encode/decode
        unsafe {
            std::env::set_var("SECRET", "floatctf-test-secret-for-jwt");
        }
        let id = Uuid::new_v4();
        let token = gen_jwt_token(id, Role::User, Some(30)).expect("encode");
        let claims = validate_jwt(token).expect("decode");
        assert_eq!(claims.sub, id);
        assert_eq!(claims.role, Role::User);
    }

    #[test]
    fn jwt_roundtrip_super_admin_role() {
        unsafe {
            std::env::set_var("SECRET", "floatctf-test-secret-for-jwt");
        }
        let id = Uuid::new_v4();
        let token = gen_jwt_token(id, Role::SuperAdmin, Some(30)).expect("encode");
        let claims = validate_jwt(token).expect("decode");
        assert_eq!(claims.sub, id);
        assert_eq!(claims.role, Role::SuperAdmin);
    }

    #[test]
    fn jwt_rejects_tampered_token() {
        unsafe {
            std::env::set_var("SECRET", "floatctf-test-secret-for-jwt");
        }
        let id = Uuid::new_v4();
        let mut token = gen_jwt_token(id, Role::User, Some(30)).expect("encode");
        token.push('x');
        assert!(validate_jwt(token).is_err());
    }
}

pub struct UserJwtGuard(users::Model);
impl UserJwtGuard {
    pub fn into_inner(self) -> users::Model {
        self.0
    }
}
pub struct SuperAdminJwtGuard(super_admin::Model);
impl SuperAdminJwtGuard {
    pub fn into_inner(self) -> super_admin::Model {
        self.0
    }
}
impl FromRequest for UserJwtGuard {
    type Error = actix_web::Error;
    type Future = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Self, Self::Error>>>>;

    fn from_request(
        req: &actix_web::HttpRequest,
        _payload: &mut actix_web::dev::Payload,
    ) -> Self::Future {
        // Clone or convert everything we need from `req` here
        let db = req.app_data::<WebDb>().cloned().unwrap();
        let auth_header = req.headers().get("Authorization").map(|h| h.clone()); // Clone header to make it owned

        Box::pin(async move {
            if let Some(auth_header) = auth_header {
                let token = auth_header.to_str().unwrap_or("").to_string(); // owned String
                if token.starts_with("Bearer ") {
                    let jwt = token.trim_start_matches("Bearer ").trim().to_string();
                    if let Ok(claims) = validate_jwt(jwt) {
                        if let Ok(Some(user)) = users::Entity::find_by_id(claims.sub)
                            .one(db.get_ref())
                            .await
                        {
                            return Ok(UserJwtGuard(user));
                        }
                    }
                }
            }

            Err(actix_web::error::ErrorUnauthorized(
                "Invalid or missing token, or contact the admin",
            ))
        })
    }
}

impl FromRequest for SuperAdminJwtGuard {
    type Error = actix_web::Error;
    type Future = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Self, Self::Error>>>>;

    fn from_request(
        req: &actix_web::HttpRequest,
        _payload: &mut actix_web::dev::Payload,
    ) -> Self::Future {
        // Clone or convert everything we need from `req` here
        let db = req.app_data::<WebDb>().cloned().unwrap();
        let auth_header = req.headers().get("Authorization").map(|h| h.clone()); // Clone header to make it owned

        Box::pin(async move {
            if let Some(auth_header) = auth_header {
                let token = auth_header.to_str().unwrap_or("").to_string(); // owned String
                if token.starts_with("Bearer ") {
                    let jwt = token.trim_start_matches("Bearer ").trim().to_string();
                    if let Ok(claims) = validate_jwt(jwt) {
                        if let Ok(Some(super_admin)) = super_admin::Entity::find_by_id(claims.sub)
                            .one(db.get_ref())
                            .await
                        {
                            return Ok(SuperAdminJwtGuard(super_admin));
                        }
                    }
                }
            }

            Err(actix_web::error::ErrorUnauthorized(
                "Invalid or missing token, or contact the admin",
            ))
        })
    }
}
