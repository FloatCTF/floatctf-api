pub mod app_error;
pub mod dto;
pub mod extractor;
pub mod sea_orm_utils;
pub mod util;
pub mod prelude;
// prelude kept only if still referenced — remove after call-site migration

mod error;
mod response;
pub use app_error::AppError;
pub use error::{UniError, UniResult};
pub use extractor::{SuperAdminJwtGuard, UserJwtGuard};
pub use response::{QueryParams, UniResponse};
pub use sea_orm_utils::{FilterMapping, apply_filters};

// Re-export dto helpers used by handlers
pub use dto::{DeleteItemsRequest, map_dto_vec};
