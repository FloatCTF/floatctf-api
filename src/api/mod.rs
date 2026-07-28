pub mod admin;
pub mod app_error;
pub mod dto;
pub mod extractor;
pub mod prelude;
pub mod sea_orm_utils;
pub mod service;
pub mod util;
pub use admin::config as admin_config;
pub use service::config as service_config;

mod error;
mod response;
pub use app_error::AppError;
pub use error::{UniError, UniResult};
pub use extractor::{SuperAdminJwtGuard, UserJwtGuard};
pub use response::{QueryParams, UniResponse};
pub use sea_orm_utils::{FilterMapping, apply_filters};
