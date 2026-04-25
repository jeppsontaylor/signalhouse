use crate::models::AppFeedback;
use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use sqlx::PgPool;

#[derive(Deserialize)]
pub struct SubmitFeedbackRequest {
    pub content: String,
}

/// POST /api/feedback — submit app-level feedback
pub async fn submit_feedback(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Json(payload): Json<SubmitFeedbackRequest>,
) -> Result<(StatusCode, Json<AppFeedback>), StatusCode> {
    auth.require_write()?;

    // 5/min cap — prevents a disgruntled user from flooding the stewards' inbox.
    let bucket_key = auth.token_id().unwrap_or(auth.user_id);
    crate::ratelimit::check_strict(bucket_key, "feedback", 5, 60)
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;

    // Validate content length
    if payload.content.trim().is_empty() || payload.content.len() > 5000 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let fb = sqlx::query_as::<_, AppFeedback>(
        r#"INSERT INTO app_feedback (user_id, content) VALUES ($1, $2) RETURNING *"#,
    )
    .bind(auth.user_id)
    .bind(&payload.content)
    .fetch_one(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to submit feedback: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    tracing::info!("Feedback submitted by user {}: {}", auth.user_id, fb.id);
    Ok((StatusCode::CREATED, Json(fb)))
}
