//! Single-node realtime fan-out backed by durable notifications.
//!
//! Postgres is the source of truth for unread badges and later replay. The in-process
//! broadcast channel is intentionally simple: it gives the v1 node live SSE delivery
//! without Redis/NATS until multi-node scale is real.

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use sqlx::PgPool;
use tokio::sync::broadcast;
use uuid::Uuid;

const CHANNEL_CAPACITY: usize = 1024;

#[derive(Clone)]
pub struct EventHub {
    tx: broadcast::Sender<RealtimeEvent>,
}

impl EventHub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(CHANNEL_CAPACITY);
        Self { tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<RealtimeEvent> {
        self.tx.subscribe()
    }

    pub fn publish(&self, event: RealtimeEvent) {
        // No active subscribers is fine; the notification row is still durable.
        let _ = self.tx.send(event);
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RealtimeEvent {
    pub id: String,
    pub user_id: Uuid,
    pub kind: String,
    pub payload: Value,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct NotificationRow {
    id: Uuid,
    user_id: Uuid,
    kind: String,
    payload: Value,
    created_at: DateTime<Utc>,
}

impl From<NotificationRow> for RealtimeEvent {
    fn from(row: NotificationRow) -> Self {
        Self {
            id: row.id.to_string(),
            user_id: row.user_id,
            kind: row.kind,
            payload: row.payload,
            created_at: row.created_at,
        }
    }
}

pub async fn notify_user(
    pool: &PgPool,
    hub: &EventHub,
    user_id: Uuid,
    kind: &str,
    payload: Value,
) -> Result<RealtimeEvent, sqlx::Error> {
    let row = sqlx::query_as::<_, NotificationRow>(
        r#"INSERT INTO notifications (user_id, kind, payload)
           VALUES ($1, $2, $3)
           RETURNING id, user_id, kind, payload, created_at"#,
    )
    .bind(user_id)
    .bind(kind)
    .bind(payload)
    .fetch_one(pool)
    .await?;

    let event = RealtimeEvent::from(row);
    hub.publish(event.clone());
    Ok(event)
}
