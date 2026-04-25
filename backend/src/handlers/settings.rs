//! Settings endpoints.
//!
//! - `GET /api/settings/public` — auth'd; returns the small slice of settings every
//!   client needs to render correctly (e.g. `synthetic_visible` so the frontend can
//!   decide whether to render the "🤖 SYNTHETIC" badge OR drop the entry entirely).
//!
//! - `GET /api/admin/settings` — steward; returns the full set with audit metadata.
//! - `PUT /api/admin/settings/:key` — steward; updates one setting in place.
//!
//! Sign / token rules: the public read is fine for any authenticated caller (token
//! or session). The admin write is steward-only AND **session-only** (no API token
//! can flip a global toggle — same privilege-escalation guard we use for token
//! creation, password change, and Vault NDA signing).

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::settings::{KEY_SYNTHETIC_VISIBLE, is_synthetic_visible, set};

#[derive(Serialize)]
pub struct PublicSettingsResponse {
    /// When false, every client should render synthetic accounts as if they don't
    /// exist (and the backend filters them out of every list endpoint anyway).
    /// When true, synthetic accounts are visible WITH a clearly-labelled badge.
    pub synthetic_visible: bool,
}

/// GET /api/settings/public — small slice of runtime config the frontend renders against.
pub async fn public_settings(
    State(pool): State<PgPool>,
    _auth: AuthUser,
) -> Json<PublicSettingsResponse> {
    Json(PublicSettingsResponse {
        synthetic_visible: is_synthetic_visible(&pool).await,
    })
}

#[derive(Serialize, sqlx::FromRow)]
pub struct AdminSettingRow {
    pub key: String,
    pub value: serde_json::Value,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

/// GET /api/admin/settings — full audit listing for stewards.
pub async fn admin_list(
    State(pool): State<PgPool>,
    auth: AuthUser,
) -> Result<Json<Vec<AdminSettingRow>>, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;
    let rows = sqlx::query_as::<_, AdminSettingRow>(
        "SELECT key, value, updated_at, updated_by FROM app_settings ORDER BY key",
    )
    .fetch_all(&pool)
    .await
    .map_err(internal)?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct UpdateSettingRequest {
    pub value: serde_json::Value,
}

/// PUT /api/admin/settings/:key — overwrite one setting.
///
/// Steward + session-only. We narrowly validate known keys so a typo can't create a
/// junk setting that a future feature accidentally inherits as a default.
pub async fn admin_update(
    State(pool): State<PgPool>,
    auth: AuthUser,
    Path(key): Path<String>,
    Json(req): Json<UpdateSettingRequest>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::require_steward_session(&auth, &pool).await?;
    if !is_known_key(&key) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !value_passes_schema(&key, &req.value) {
        return Err(StatusCode::BAD_REQUEST);
    }
    set(&pool, &key, req.value, auth.user_id)
        .await
        .map_err(internal)?;
    tracing::info!("admin setting updated: key={} by={}", key, auth.user_id);
    Ok(StatusCode::NO_CONTENT)
}

/// Allow-list of keys the admin endpoint will accept. Keeps a typo from spawning a
/// rogue setting row. Add new keys here when you add new settings to `settings.rs`.
fn is_known_key(key: &str) -> bool {
    matches!(key, KEY_SYNTHETIC_VISIBLE)
}

/// Validate that the JSON value matches the schema we expect for the given key.
/// Today every known key is a boolean; this function will grow as we add typed
/// settings.
fn value_passes_schema(key: &str, value: &serde_json::Value) -> bool {
    match key {
        KEY_SYNTHETIC_VISIBLE => value.is_boolean(),
        _ => false, // unreachable while the allow-list above stays narrow
    }
}

fn internal(e: sqlx::Error) -> StatusCode {
    tracing::error!("settings handler db error: {}", e);
    StatusCode::INTERNAL_SERVER_ERROR
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn known_key_recognises_the_synthetic_toggle() {
        assert!(is_known_key("synthetic_accounts_visible"));
        assert!(!is_known_key("rogue_key"));
        assert!(!is_known_key(""));
    }

    #[test]
    fn schema_check_rejects_non_bool_for_bool_key() {
        assert!(value_passes_schema(
            "synthetic_accounts_visible",
            &json!(true)
        ));
        assert!(value_passes_schema(
            "synthetic_accounts_visible",
            &json!(false)
        ));
        assert!(!value_passes_schema(
            "synthetic_accounts_visible",
            &json!("yes")
        ));
        assert!(!value_passes_schema(
            "synthetic_accounts_visible",
            &json!(1)
        ));
        assert!(!value_passes_schema(
            "synthetic_accounts_visible",
            &json!(null)
        ));
        assert!(!value_passes_schema(
            "synthetic_accounts_visible",
            &json!({})
        ));
    }
}
