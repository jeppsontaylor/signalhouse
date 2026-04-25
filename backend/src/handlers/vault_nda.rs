//! Vault NDA endpoints.
//!
//! - `GET  /api/vault-nda/text`                          — public; returns the legal text + version + hash
//! - `GET  /api/vault-nda/me`                             — auth'd; this user's signature (or null)
//! - `POST /api/vault-nda/sign`                           — auth'd, **session-only**; record a signature
//! - `GET  /api/vault-nda/me/document.html`              — auth'd; my signed document, printable HTML
//! - `GET  /api/vault-nda/signatures/:user_id/document.html` — Vault Members only;
//!   another signer's document, so that an injured party can prosecute directly.
//! - `GET  /api/admin/vault-nda/signatures`               — steward; list all signatures
//!
//! Sign is **session-only** — an API token can't legally bind a human, so we refuse
//! to accept token-authenticated signatures.

use axum::{
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, Json},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::net::SocketAddr;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::vault_nda::{
    LEGAL_REVIEW_REQUIRED, VAULT_NDA_TEXT, VAULT_NDA_VERSION, current_text_hash, is_signer,
};

#[derive(Serialize)]
pub struct VaultNdaTextResponse {
    pub version: &'static str,
    pub hash: String,
    pub text: &'static str,
    pub legal_review_notice: &'static str,
}

/// GET /api/vault-nda/text — public. Lets the user (or a third-party tool) see what
/// they'd be signing without committing to anything. Returned `hash` is the integrity
/// anchor that gets stored on the signature row.
pub async fn text() -> Json<VaultNdaTextResponse> {
    Json(VaultNdaTextResponse {
        version: VAULT_NDA_VERSION,
        hash: current_text_hash(),
        text: VAULT_NDA_TEXT,
        legal_review_notice: LEGAL_REVIEW_REQUIRED,
    })
}

#[derive(Serialize, sqlx::FromRow)]
pub struct VaultNdaSignatureView {
    pub id: Uuid,
    pub user_id: Uuid,
    pub nda_version: String,
    pub signed_text_hash: String,
    pub signature_name: String,
    pub signed_at: DateTime<Utc>,
    // We deliberately don't return ip_address / user_agent on the public status —
    // those live on the document HTML for legal purposes only.
}

#[derive(Serialize)]
pub struct VaultNdaStatusResponse {
    pub current_version: &'static str,
    pub current_hash: String,
    pub signed: bool,
    pub signature: Option<VaultNdaSignatureView>,
    /// True iff `signed` AND `signature.nda_version == current_version`. The handler
    /// derives this so the frontend doesn't have to compare strings.
    pub vault_access: bool,
}

/// GET /api/vault-nda/me — current user's Vault NDA status.
pub async fn my_status(
    State(pool): State<PgPool>,
    auth: AuthUser,
) -> Result<Json<VaultNdaStatusResponse>, StatusCode> {
    let signature = sqlx::query_as::<_, VaultNdaSignatureView>(
        r#"SELECT id, user_id, nda_version, signed_text_hash, signature_name, signed_at
           FROM vault_nda_signatures
           WHERE user_id = $1
           ORDER BY signed_at DESC
           LIMIT 1"#,
    )
    .bind(auth.user_id)
    .fetch_optional(&pool)
    .await
    .map_err(internal)?;

    let vault_access = signature
        .as_ref()
        .map(|s| s.nda_version == VAULT_NDA_VERSION)
        .unwrap_or(false);

    Ok(Json(VaultNdaStatusResponse {
        current_version: VAULT_NDA_VERSION,
        current_hash: current_text_hash(),
        signed: signature.is_some(),
        signature,
        vault_access,
    }))
}

#[derive(Deserialize)]
pub struct SignRequest {
    /// The legal name typed into the signature box. Stored verbatim; appears on the
    /// generated document as the binding signature.
    pub signature_name: String,
    /// Echoed back from `GET /text`. Forces the client to acknowledge the exact hash
    /// it intends to sign — if the server's hash drifted in flight, we reject the
    /// request rather than silently accepting a different version.
    pub acknowledged_text_hash: String,
}

#[derive(Serialize)]
pub struct SignResponse {
    pub signature: VaultNdaSignatureView,
    pub vault_access: bool,
}

/// POST /api/vault-nda/sign — record an electronic signature. Session-only.
pub async fn sign(
    State(pool): State<PgPool>,
    auth: AuthUser,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<SignRequest>,
) -> Result<(StatusCode, Json<SignResponse>), StatusCode> {
    // Tokens cannot legally bind a human. Privilege-escalation guard mirrors
    // `/api/tokens` and `/api/auth/change-password`.
    auth.require_session()?;

    let signature_name = req.signature_name.trim();
    if signature_name.is_empty() || signature_name.len() > 200 {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Hash check — if the client agreed to a stale hash, force them to re-fetch.
    let current = current_text_hash();
    if req.acknowledged_text_hash != current {
        return Err(StatusCode::CONFLICT);
    }

    // Forensic capture: IP via the same helper the rate limiter uses (X-Forwarded-For
    // when TRUST_FORWARDED_FOR=1, else the direct peer); user-agent verbatim. We bind
    // the IP as a string and let Postgres cast to INET — saves us a sqlx feature.
    let ip_str = crate::ratelimit::client_ip(&headers, peer.ip()).to_string();
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    // Insert. Unique constraint (user_id, nda_version) means a duplicate signature
    // on the same version returns CONFLICT — UI uses that to flip to "already signed".
    let res = sqlx::query_as::<_, VaultNdaSignatureView>(
        r#"INSERT INTO vault_nda_signatures
            (user_id, nda_version, signed_text_hash, signature_name, ip_address, user_agent)
           VALUES ($1, $2, $3, $4, $5::INET, $6)
           RETURNING id, user_id, nda_version, signed_text_hash, signature_name, signed_at"#,
    )
    .bind(auth.user_id)
    .bind(VAULT_NDA_VERSION)
    .bind(&current)
    .bind(signature_name)
    .bind(&ip_str)
    .bind(&ua)
    .fetch_one(&pool)
    .await;

    let signature = match res {
        Ok(s) => s,
        Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
            return Err(StatusCode::CONFLICT);
        }
        Err(e) => {
            tracing::error!("vault NDA sign insert failed: {}", e);
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    Ok((
        StatusCode::CREATED,
        Json(SignResponse {
            signature,
            vault_access: true,
        }),
    ))
}

/// GET /api/vault-nda/me/document.html — my signed document, ready to print to PDF.
pub async fn my_document(
    State(pool): State<PgPool>,
    auth: AuthUser,
) -> Result<Html<String>, StatusCode> {
    render_document_for(&pool, auth.user_id).await
}

/// GET /api/vault-nda/signatures/:user_id/document.html — another signer's document.
///
/// Only Vault Members may retrieve another signer's document. This is the "I want
/// to prosecute someone for breach" path — the platform acts as a registrar of the
/// signed agreements between members. Every retrieval is logged.
pub async fn other_document(
    State(pool): State<PgPool>,
    auth: AuthUser,
    Path(target_user_id): Path<Uuid>,
) -> Result<Html<String>, StatusCode> {
    if !is_signer(&pool, auth.user_id).await {
        return Err(StatusCode::FORBIDDEN);
    }
    tracing::info!(
        "vault NDA document access: requester={} target={}",
        auth.user_id,
        target_user_id
    );
    render_document_for(&pool, target_user_id).await
}

#[derive(serde::Serialize, sqlx::FromRow)]
struct DocumentRow {
    user_display_name: String,
    user_username: String,
    nda_version: String,
    signed_text_hash: String,
    signature_name: String,
    /// Cast to TEXT in the SELECT below so we don't need the sqlx `ipnetwork` feature.
    ip_address: Option<String>,
    user_agent: Option<String>,
    signed_at: DateTime<Utc>,
}

async fn render_document_for(pool: &PgPool, user_id: Uuid) -> Result<Html<String>, StatusCode> {
    let row = sqlx::query_as::<_, DocumentRow>(
        r#"SELECT
              u.display_name AS user_display_name,
              u.linkedin_id::TEXT AS user_username,
              s.nda_version,
              s.signed_text_hash,
              s.signature_name,
              s.ip_address::TEXT AS ip_address,
              s.user_agent,
              s.signed_at
           FROM vault_nda_signatures s
           JOIN users u ON u.id = s.user_id
           WHERE s.user_id = $1
           ORDER BY s.signed_at DESC
           LIMIT 1"#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?
    .ok_or(StatusCode::NOT_FOUND)?;

    let hash_short = &row.signed_text_hash[..16];
    let ip = row.ip_address.unwrap_or_else(|| "(not recorded)".into());
    let ua = row.user_agent.unwrap_or_else(|| "(not recorded)".into());
    let body_paragraphs = VAULT_NDA_TEXT
        .split("\n\n")
        .map(|p| format!("<p>{}</p>", html_escape(p)))
        .collect::<Vec<_>>()
        .join("\n");

    let html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Signal House Vault NDA — Signed by {sig_name}</title>
<style>
  @media print {{ .no-print {{ display: none }} }}
  body {{ max-width: 7in; margin: 1in auto; padding: 0 0.5in; font-family: Georgia, "Times New Roman", serif; line-height: 1.5; color: #111; }}
  h1 {{ font-size: 18pt; text-align: center; margin-bottom: 0.5em; }}
  .meta {{ background: #f5f5f5; padding: 12px 16px; border: 1px solid #ddd; border-radius: 4px; margin: 24px 0; font-family: 'Courier New', monospace; font-size: 11pt; }}
  .meta dt {{ font-weight: bold; float: left; width: 11em; }}
  .meta dd {{ margin: 0 0 4px 11em; }}
  .signature-block {{ margin-top: 36px; padding-top: 12px; border-top: 2px solid #111; }}
  .signature-block .name {{ font-family: 'Brush Script MT', cursive; font-size: 24pt; margin: 8px 0 4px; }}
  .print-btn {{ background: #111; color: #fff; padding: 10px 20px; border: 0; border-radius: 4px; cursor: pointer; font-size: 14px; margin-bottom: 24px; }}
  p {{ margin: 0 0 0.8em; white-space: pre-wrap; }}
  .integrity {{ font-family: 'Courier New', monospace; font-size: 10pt; color: #555; margin-top: 24px; padding-top: 12px; border-top: 1px solid #ccc; }}
</style>
</head>
<body>
  <button class="no-print print-btn" onclick="window.print()">🖨 Print to PDF</button>
  <h1>SIGNAL HOUSE VAULT NDA — EXECUTED COPY</h1>

  <dl class="meta">
    <dt>Signer (legal name):</dt> <dd>{sig_name}</dd>
    <dt>Username:</dt> <dd>{username}</dd>
    <dt>Display name:</dt> <dd>{display_name}</dd>
    <dt>Signed at (UTC):</dt> <dd>{signed_at}</dd>
    <dt>NDA version:</dt> <dd>{version}</dd>
    <dt>Source IP:</dt> <dd>{ip}</dd>
    <dt>User agent:</dt> <dd>{ua}</dd>
    <dt>Document hash:</dt> <dd>{hash} <em>(SHA-256, first 16: {hash_short}…)</em></dd>
  </dl>

  {body}

  <div class="signature-block">
    <div>Electronically signed by:</div>
    <div class="name">{sig_name}</div>
    <div>on {signed_at} UTC</div>
  </div>

  <div class="integrity">
    Integrity: this document corresponds to a signature row whose stored hash matches
    the SHA-256 of the canonical Vault NDA text v{version}. Tampering with the text
    on this page does not change the binding agreement, which is fixed by the hash
    above and the row in the Signal House signature register.
  </div>
</body>
</html>"#,
        sig_name = html_escape(&row.signature_name),
        username = html_escape(&row.user_username),
        display_name = html_escape(&row.user_display_name),
        signed_at = row.signed_at.format("%Y-%m-%d %H:%M:%S"),
        version = html_escape(&row.nda_version),
        ip = html_escape(&ip),
        ua = html_escape(&ua),
        hash = html_escape(&row.signed_text_hash),
        hash_short = html_escape(hash_short),
        body = body_paragraphs,
    );

    Ok(Html(html))
}

/// GET /api/admin/vault-nda/signatures — every signature, for steward audit.
pub async fn admin_list(
    State(pool): State<PgPool>,
    auth: AuthUser,
) -> Result<Json<Vec<VaultNdaSignatureView>>, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;
    let rows = sqlx::query_as::<_, VaultNdaSignatureView>(
        r#"SELECT id, user_id, nda_version, signed_text_hash, signature_name, signed_at
           FROM vault_nda_signatures
           ORDER BY signed_at DESC"#,
    )
    .fetch_all(&pool)
    .await
    .map_err(internal)?;
    Ok(Json(rows))
}

fn internal(e: sqlx::Error) -> StatusCode {
    tracing::error!("vault_nda handler db error: {}", e);
    StatusCode::INTERNAL_SERVER_ERROR
}

/// Minimal HTML escape — the document is server-rendered into a static template and
/// the only user-controlled fields are the signer's typed name + their username +
/// the IP/UA we captured. All four can plausibly contain `<` or `&`.
fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_escape_handles_all_meta_chars() {
        assert_eq!(
            html_escape("<script>alert('x' & \"y\")</script>"),
            "&lt;script&gt;alert(&#39;x&#39; &amp; &quot;y&quot;)&lt;/script&gt;"
        );
    }

    #[test]
    fn html_escape_passes_plain_text() {
        assert_eq!(
            html_escape("Plain ascii name 1234"),
            "Plain ascii name 1234"
        );
    }
}
