mod auth;
mod db;
mod handlers;
mod models;
mod seed;

use axum::{
    extract::FromRef,
    routing::{get, post, put, delete},
    Router,
};
use sqlx::PgPool;
use std::net::SocketAddr;
use tower_http::cors::{Any, CorsLayer};

use crate::auth::JwtSecret;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub jwt_secret: JwtSecret,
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

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let jwt_secret = std::env::var("JWT_SECRET").unwrap_or_else(|_| "dev-secret".to_string());

    let pool = db::create_pool(&database_url).await;

    // Migrations are run via: docker exec -i signalhouse-db-1 psql -U signalhouse -d signalhouse < migrations/0001_init.sql
    tracing::info!("Database pool connected");

    // Seed data
    seed::seed_database(&pool).await;

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let state = AppState {
        pool,
        jwt_secret: JwtSecret(jwt_secret),
    };

    let app = Router::new()
        // Public routes
        .route("/api/health", get(|| async { "SignalHouse API running" }))
        .route("/api/auth/login", post(handlers::auth::login))
        .route("/api/auth/signup", post(handlers::auth::signup))
        .route("/api/invites/{code}", get(handlers::invites::validate_invite))
        // Protected routes
        .route("/api/auth/me", get(handlers::auth::me))
        .route("/api/auth/sign-nda", post(handlers::auth::sign_nda))
        .route("/api/rooms", get(handlers::rooms::list_rooms))
        .route("/api/rooms/{slug}", get(handlers::rooms::get_room))
        .route("/api/rooms/{slug}/threads", get(handlers::threads::list_threads))
        .route("/api/rooms/{slug}/threads/new", post(handlers::threads::create_thread))
        .route("/api/threads/{id}", get(handlers::threads::get_thread))
        .route("/api/threads/{id}", delete(handlers::threads::delete_thread))
        .route("/api/threads/{id}/posts", get(handlers::posts::list_posts))
        .route("/api/threads/{id}/posts", post(handlers::posts::create_post))
        .route("/api/posts/{id}", delete(handlers::posts::delete_post))
        .route("/api/posts/{id}/feedback", post(handlers::posts::create_feedback))
        .route("/api/posts/{id}/changed_mind", post(handlers::posts::changed_mind))
        .route("/api/users", get(handlers::users::list_users))
        .route("/api/users/{id}", get(handlers::users::get_user))
        .route("/api/users/me/profile", put(handlers::users::update_profile))
        .route("/api/admin/users", get(handlers::users::admin_list_users))
        .route("/api/admin/users/{id}/suspend", put(handlers::users::admin_suspend_user))
        .route("/api/admin/users/{id}/restore", put(handlers::users::admin_restore_user))
        .route("/api/invites", post(handlers::invites::generate_invite))
        .route("/api/my-invites", get(handlers::invites::my_invites))
        .route("/api/dm", get(handlers::dms::list_conversations))
        .route("/api/dm/{user_id}", get(handlers::dms::get_messages))
        .route("/api/dm/{user_id}/send", post(handlers::dms::send_message))
        .route("/api/flags", post(handlers::flags::create_flag))
        .layer(cors)
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3001));
    tracing::info!("🏠 SignalHouse backend listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
