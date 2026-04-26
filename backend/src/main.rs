mod auth;
mod cleanup;
mod db;
mod error;
mod events;
mod handlers;
mod models;
mod password;
mod ratelimit;
mod request_id;
mod seed;
mod settings;
mod tokens;
mod usage;
mod vault_nda;

/// Re-export of the pure-domain crate so handlers can write
/// `use crate::domain::{UserId, DisplayName}` without pulling in the full
/// `sh_domain::` path. This is the migration path: new code uses typed IDs
/// and validated value objects from here; existing handlers stay on `String`
/// until they're touched for another reason.
pub use sh_domain as domain;

use axum::{
    Router,
    extract::{DefaultBodyLimit, FromRef, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
};
use http::{HeaderValue, Method, header};
use sqlx::PgPool;
use std::net::SocketAddr;
use std::time::Duration;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;

use crate::auth::JwtSecret;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub jwt_secret: JwtSecret,
    pub events: events::EventHub,
}

impl FromRef<AppState> for PgPool {
    fn from_ref(state: &AppState) -> PgPool {
        state.pool.clone()
    }
}

impl FromRef<AppState> for JwtSecret {
    fn from_ref(state: &AppState) -> JwtSecret {
        state.jwt_secret.clone()
    }
}

impl FromRef<AppState> for events::EventHub {
    fn from_ref(state: &AppState) -> events::EventHub {
        state.events.clone()
    }
}

/// Real DB-backed health check. Returns 200 only if a `SELECT 1` succeeds. Load
/// balancers should point at this path.
async fn health(State(pool): State<PgPool>) -> impl IntoResponse {
    match sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&pool)
        .await
    {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(e) => {
            tracing::error!("health check failed: {}", e);
            (StatusCode::SERVICE_UNAVAILABLE, "db down")
        }
    }
}

/// Read the configured pool max from the env (mirrors `db::create_pool`).
/// Falls back to the same default `db::create_pool` uses so /metrics and
/// /health/db never disagree with the actual pool. We re-read the env on
/// every call rather than caching so an operator can hot-reload via
/// SIGHUP-style restarts without surprises.
fn configured_db_max_connections() -> u32 {
    std::env::var("DB_MAX_CONNECTIONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5)
}

/// JSON health check with DB pool saturation stats. Useful for ops dashboards
/// that want richer info than the bare 200/503 from `/api/health`.
///
/// Wire shape (stable):
/// ```json
/// { "status": "ok",
///   "db": { "ok": true, "size": 4, "idle": 3, "max_size": 5 } }
/// ```
async fn health_db(State(pool): State<PgPool>) -> impl IntoResponse {
    let alive = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&pool)
        .await
        .is_ok();
    let body = serde_json::json!({
        "status": if alive { "ok" } else { "degraded" },
        "db": {
            "ok": alive,
            "size": pool.size(),
            "idle": pool.num_idle(),
            "max_size": configured_db_max_connections(),
        }
    });
    let status = if alive {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, axum::Json(body))
}

/// Prometheus text-format metrics endpoint.
///
/// Exposes:
///   * `signalhouse_up` (gauge) — process is alive (always 1).
///   * `signalhouse_db_pool_size` (gauge) — total connections in the pool.
///   * `signalhouse_db_pool_idle` (gauge) — idle connections.
///   * `signalhouse_db_pool_max` (gauge) — pool capacity (from env).
///   * `signalhouse_db_alive` (gauge) — 1 if `SELECT 1` succeeded just now.
///
/// Hand-rolled to avoid the `prometheus` crate dep. When we add request-rate
/// counters (Phase 6+), switch to `axum-prometheus` or wire the `prometheus`
/// crate properly.
async fn metrics(State(pool): State<PgPool>) -> impl IntoResponse {
    let alive = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&pool)
        .await
        .is_ok();
    let max = configured_db_max_connections();
    let mut out = String::with_capacity(512);
    use std::fmt::Write;
    let _ = writeln!(out, "# HELP signalhouse_up Process is alive.");
    let _ = writeln!(out, "# TYPE signalhouse_up gauge");
    let _ = writeln!(out, "signalhouse_up 1");
    let _ = writeln!(
        out,
        "# HELP signalhouse_db_alive 1 if a probing SELECT 1 just succeeded."
    );
    let _ = writeln!(out, "# TYPE signalhouse_db_alive gauge");
    let _ = writeln!(out, "signalhouse_db_alive {}", u8::from(alive));
    let _ = writeln!(
        out,
        "# HELP signalhouse_db_pool_size Connections currently held by the pool."
    );
    let _ = writeln!(out, "# TYPE signalhouse_db_pool_size gauge");
    let _ = writeln!(out, "signalhouse_db_pool_size {}", pool.size());
    let _ = writeln!(
        out,
        "# HELP signalhouse_db_pool_idle Idle connections in the pool."
    );
    let _ = writeln!(out, "# TYPE signalhouse_db_pool_idle gauge");
    let _ = writeln!(out, "signalhouse_db_pool_idle {}", pool.num_idle());
    let _ = writeln!(
        out,
        "# HELP signalhouse_db_pool_max Configured pool capacity (DB_MAX_CONNECTIONS)."
    );
    let _ = writeln!(out, "# TYPE signalhouse_db_pool_max gauge");
    let _ = writeln!(out, "signalhouse_db_pool_max {max}");
    (
        StatusCode::OK,
        [(http::header::CONTENT_TYPE, "text/plain; version=0.0.4")],
        out,
    )
}

#[tokio::main]
async fn main() {
    init_tracing();
    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let jwt_secret = resolve_jwt_secret();

    // Release-build enforcement: we refuse to start in prod without the env vars
    // needed to be safe. These panics fire BEFORE the listener binds so an orchestrator
    // sees a boot failure rather than a half-configured server.
    if !cfg!(debug_assertions) {
        if std::env::var("FRONTEND_ORIGIN").is_err() {
            panic!("FRONTEND_ORIGIN must be set in release builds (no localhost fallback)");
        }
        let cookie_secure = std::env::var("COOKIE_SECURE").unwrap_or_default();
        if cookie_secure != "1" && !cookie_secure.eq_ignore_ascii_case("true") {
            panic!("COOKIE_SECURE must be 1 in release builds to prevent cookie-over-HTTP");
        }
        if std::env::var("SEED_ENABLED")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
        {
            panic!(
                "SEED_ENABLED must not be set in release builds (would create fake users in prod)"
            );
        }
    }

    let pool = db::create_pool(&database_url).await;

    if std::env::var("RUN_MIGRATIONS").is_ok_and(|v| !v.is_empty() && v != "0") {
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("Failed to run database migrations");
        tracing::info!("Database pool connected and embedded migrations applied");
    } else {
        tracing::info!(
            "Database pool connected (migrations skipped; set RUN_MIGRATIONS=1 to apply ./migrations automatically)"
        );
    }

    seed::bootstrap_admin(&pool).await;
    seed::seed_community(&pool).await;
    seed::seed_product_content(&pool).await;
    seed::seed_database(&pool).await;
    cleanup::spawn(pool.clone());

    let cors = build_cors();

    let state = AppState {
        pool: pool.clone(),
        jwt_secret: JwtSecret(jwt_secret),
        events: events::EventHub::new(),
    };

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/health/db", get(health_db))
        .route("/metrics", get(metrics))
        // Public routes (auth endpoints have their own internal IP rate-limiter).
        .route("/api/auth/login", post(handlers::auth::login))
        .route("/api/auth/signup", post(handlers::auth::signup))
        .route(
            "/api/auth/request-password-reset",
            post(handlers::password_reset::request_reset),
        )
        .route(
            "/api/auth/reset-password",
            post(handlers::password_reset::reset_password),
        )
        .route("/api/invites/{code}", get(handlers::invites::validate_invite).delete(handlers::invites::delete_invite))
        // Protected routes
        .route("/api/auth/me", get(handlers::auth::me))
        .route("/api/auth/logout", post(handlers::auth::logout))
        .route("/api/auth/change-password", put(handlers::auth::change_password))
        .route("/api/auth/sign-nda", post(handlers::auth::sign_nda))
        .route("/api/events", get(handlers::events::stream))
        .route("/api/commons", get(handlers::rooms::get_commons))
        .route("/api/rooms", get(handlers::rooms::list_rooms))
        .route("/api/rooms/{slug}", get(handlers::rooms::get_room))
        .route("/api/rooms/{slug}/threads", get(handlers::threads::list_threads))
        .route("/api/rooms/{slug}/threads/new", post(handlers::threads::create_thread))
        .route("/api/threads/{id}", get(handlers::threads::get_thread))
        .route("/api/threads/{id}", delete(handlers::threads::delete_thread))
        .route("/api/threads/{id}/export", post(handlers::threads::export_thread))
        .route("/api/threads/{id}/complete", post(handlers::threads::complete_thread))
        .route("/api/threads/{id}/posts", get(handlers::posts::list_posts))
        .route("/api/threads/{id}/posts", post(handlers::posts::create_post))
        .route("/api/posts/{id}", delete(handlers::posts::delete_post))
        .route("/api/posts/{id}/feedback", post(handlers::posts::create_feedback))
        .route("/api/posts/{id}/changed_mind", post(handlers::posts::changed_mind))
        .route("/api/users", get(handlers::users::list_users))
        .route("/api/users/{id}", get(handlers::users::get_user))
        .route("/api/users/me/profile", put(handlers::users::update_profile))
        .route("/api/users/me/social-breakdown", get(handlers::users::social_breakdown))
        .route("/api/users/me/export", get(handlers::users::export_my_data))
        .route("/api/users/me", delete(handlers::users::delete_my_account))
        .route("/api/admin/users", get(handlers::users::admin_list_users))
        .route("/api/admin/users/{id}/suspend", put(handlers::users::admin_suspend_user))
        .route("/api/admin/users/{id}/restore", put(handlers::users::admin_restore_user))
        .route("/api/admin/users/{id}/reset-password", put(handlers::users::admin_reset_password))
        .route("/api/invites", post(handlers::invites::generate_invite))
        .route("/api/my-invites", get(handlers::invites::my_invites))
        .route("/api/dm", get(handlers::dms::list_conversations))
        .route("/api/dm/{user_id}", get(handlers::dms::get_messages))
        .route("/api/dm/{user_id}/send", post(handlers::dms::send_message))
        .route("/api/flags", post(handlers::flags::create_flag))
        .route("/api/admin/flags/{target_id}", delete(handlers::flags::clear_flags))
        .route("/api/admin/threads/{id}/reset", put(handlers::threads::reset_thread))
        .route(
            "/api/admin/password-reset-requests",
            get(handlers::password_reset::admin_list_pending),
        )
        .route(
            "/api/admin/password-reset-requests/{id}/approve",
            post(handlers::password_reset::admin_approve),
        )
        .route(
            "/api/admin/password-reset-requests/{id}/reject",
            post(handlers::password_reset::admin_reject),
        )
        .route("/api/feedback", post(handlers::feedback::submit_feedback))
        // Client-side error reporter. NO auth — must capture errors that
        // happen before login. Per-IP rate limited.
        .route(
            "/api/client-errors",
            post(handlers::client_errors::report),
        )
        .route("/api/tokens", get(handlers::tokens::list).post(handlers::tokens::create))
        .route("/api/tokens/{id}", delete(handlers::tokens::revoke))
        .route("/api/tokens/{id}/usage", get(handlers::tokens::usage))
        .route("/api/agent/whoami", get(handlers::tokens::whoami))
        .route("/api/openapi.json", get(handlers::openapi::openapi_spec))
        // Vault NDA. Text is public so anyone can review before signing; everything
        // else is auth'd. Sign is session-only (enforced in-handler).
        .route("/api/vault-nda/text", get(handlers::vault_nda::text))
        .route("/api/vault-nda/me", get(handlers::vault_nda::my_status))
        .route("/api/vault-nda/sign", post(handlers::vault_nda::sign))
        .route("/api/vault-nda/me/document.html", get(handlers::vault_nda::my_document))
        .route("/api/vault-nda/signatures/{user_id}/document.html", get(handlers::vault_nda::other_document))
        .route("/api/admin/vault-nda/signatures", get(handlers::vault_nda::admin_list))
        // Runtime app settings — public read for client-side rendering decisions,
        // steward-only write (and session-only — no API token can flip a global flag).
        .route("/api/settings/public", get(handlers::settings::public_settings))
        .route("/api/admin/settings", get(handlers::settings::admin_list))
        .route("/api/admin/settings/{key}", put(handlers::settings::admin_update))
        .route("/api/room-petitions", get(handlers::petitions::list_petitions).post(handlers::petitions::create_petition))
        .route("/api/room-petitions/{id}/vote", post(handlers::petitions::vote_petition))
        .route("/api/admin/room-petitions/{id}/approve", post(handlers::petitions::admin_approve_petition))
        .route("/api/admin/room-petitions/{id}/reject", post(handlers::petitions::admin_reject_petition))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .layer(middleware::from_fn(csrf_guard))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
        .layer(cors)
        .layer(CompressionLayer::new())
        .layer(SetResponseHeaderLayer::overriding(
            http::header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            http::header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            http::header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            http::header::STRICT_TRANSPORT_SECURITY,
            // 2 years, all subdomains, preload-list eligible.
            HeaderValue::from_static("max-age=63072000; includeSubDomains; preload"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            http::header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src https://fonts.gstatic.com; img-src * data:; connect-src 'self'"),
        ))
        // Outermost: every response (including ones from inner timeouts / CSRF
        // rejections) gets `x-trace-id`, and every log line emitted while the
        // request is in flight is correlated via the `trace_id` span field.
        .layer(middleware::from_fn(request_id::trace_id_layer))
        .with_state(state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3001);
    let bind_host: std::net::IpAddr = std::env::var("BIND_HOST")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| std::net::IpAddr::from([0, 0, 0, 0]));
    let addr = SocketAddr::from((bind_host, port));
    tracing::info!("🏠 SignalHouse backend listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind failed");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .expect("server error");
}

/// Origin/Referer guard for cookie-authenticated mutations.
///
/// Bearer API tokens remain the automation path and do not carry browser ambient
/// authority, so they are not forced through this check. If a request includes the
/// session cookie and mutates state, it must come from the configured frontend origin.
async fn csrf_guard(req: Request, next: Next) -> Result<Response, StatusCode> {
    if is_safe_method(req.method()) || !has_session_cookie(req.headers()) {
        return Ok(next.run(req).await);
    }
    if request_origin_is_trusted(req.headers()) {
        Ok(next.run(req).await)
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}

fn is_safe_method(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

fn has_session_cookie(headers: &HeaderMap) -> bool {
    headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(|cookies| {
            cookies.split(';').map(str::trim).any(|cookie| {
                cookie.starts_with(crate::auth::SESSION_COOKIE)
                    && cookie.as_bytes().get(crate::auth::SESSION_COOKIE.len()) == Some(&b'=')
            })
        })
        .unwrap_or(false)
}

fn request_origin_is_trusted(headers: &HeaderMap) -> bool {
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        return origin_is_trusted(origin);
    }
    if let Some(referer) = headers.get(header::REFERER).and_then(|v| v.to_str().ok()) {
        return referer_is_trusted(referer);
    }
    false
}

fn origin_is_trusted(origin: &str) -> bool {
    let origin = origin.trim_end_matches('/');
    trusted_origins().iter().any(|trusted| origin == trusted)
}

fn referer_is_trusted(referer: &str) -> bool {
    let referer = referer.trim();
    trusted_origins()
        .iter()
        .any(|trusted| referer == trusted || referer.starts_with(&format!("{}/", trusted)))
}

fn trusted_origins() -> Vec<String> {
    std::env::var("CSRF_TRUSTED_ORIGINS")
        .or_else(|_| std::env::var("FRONTEND_ORIGIN"))
        .unwrap_or_else(|_| "http://localhost:5173,http://127.0.0.1:5173".to_string())
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches('/').to_string())
        .collect()
}

/// Resolve the JWT secret, enforcing strength in release builds.
fn resolve_jwt_secret() -> String {
    match std::env::var("JWT_SECRET") {
        Ok(s) if s.len() >= 32 => s,
        Ok(s) => {
            if cfg!(debug_assertions) {
                tracing::warn!(
                    "JWT_SECRET is shorter than 32 bytes — only acceptable in development"
                );
                s
            } else {
                panic!("JWT_SECRET must be at least 32 bytes in release builds");
            }
        }
        Err(_) => {
            if cfg!(debug_assertions) {
                tracing::warn!("JWT_SECRET unset — using insecure development fallback");
                "dev-secret-do-not-use-in-production-32b!".to_string()
            } else {
                panic!("JWT_SECRET must be set");
            }
        }
    }
}

/// Build the CORS layer from `FRONTEND_ORIGIN` (comma-separated).
fn build_cors() -> CorsLayer {
    let frontend_origins = std::env::var("FRONTEND_ORIGIN")
        .unwrap_or_else(|_| "http://localhost:5173,http://127.0.0.1:5173".to_string());
    let origins: Vec<HeaderValue> = frontend_origins
        .split(',')
        .filter_map(|s| s.trim().parse::<HeaderValue>().ok())
        .collect();
    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            http::header::CONTENT_TYPE,
            http::header::AUTHORIZATION,
            http::header::ACCEPT,
        ])
        .allow_credentials(true)
}

/// Initialise tracing. JSON output when `LOG_FORMAT=json`, human-readable otherwise.
///
/// In JSON mode we include the current span list so each log line carries the
/// `trace_id` field set by `request_id::trace_id_layer`. Operators correlate
/// errors across services by that id; the `x-trace-id` response header lets
/// end users quote it in bug reports.
fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,signalhouse_backend=debug,sqlx=warn"));
    let json = std::env::var("LOG_FORMAT")
        .map(|v| v == "json")
        .unwrap_or(false);
    if json {
        tracing_subscriber::fmt()
            .json()
            // Include the trace_id span field on every log line.
            .with_current_span(true)
            .with_span_list(false)
            .with_env_filter(env_filter)
            .init();
    } else {
        tracing_subscriber::fmt().with_env_filter(env_filter).init();
    }
}

/// Drain in-flight requests on SIGTERM/SIGINT. Gives Kubernetes/Fly.io its grace period.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received; draining in-flight requests");
}
