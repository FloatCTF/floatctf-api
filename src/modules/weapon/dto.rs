//! Weapon request / form DTOs.

use actix_multipart::form::{MultipartForm, tempfile::TempFile};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateWeaponRequest {
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub has_file: bool,
    pub file_url: String,
    pub download_count: i64,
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

#[derive(Debug, MultipartForm)]
pub struct WeaponForm {
    #[multipart(limit = "10240MB")]
    pub weapon: TempFile,
}
