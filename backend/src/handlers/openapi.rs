//! OpenAPI spec endpoint.
//!
//! The spec lives as plain JSON at `backend/openapi.json` instead of one enormous
//! `serde_json::json!` macro. That keeps Rust compile times predictable and gives
//! frontend/agent tooling a stable contract artifact to diff and type-generate from.

use axum::Json;
use serde_json::Value;

pub async fn openapi_spec() -> Json<Value> {
    Json(spec())
}

fn spec() -> Value {
    serde_json::from_str(include_str!("../../openapi.json"))
        .expect("backend/openapi.json must be valid OpenAPI JSON")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_openapi_spec_is_valid_json_with_expected_version() {
        let spec = spec();
        assert_eq!(spec["openapi"], "3.0.3");
        assert!(spec["paths"]["/auth/login"].is_object());
        assert!(spec["paths"]["/events"].is_object());
    }
}
