use axum::{
    extract::State,
    http::HeaderMap,
    response::sse::{Event, KeepAlive, Sse},
};
use std::{convert::Infallible, time::Duration};
use tokio_stream::{Stream, StreamExt, wrappers::BroadcastStream};

use crate::auth::AuthUser;
use crate::events::EventHub;

/// GET /api/events — authenticated Server-Sent Events stream.
///
/// The stream is single-node by design. `Last-Event-ID` is accepted and logged so
/// clients can already implement the reconnect contract; durable replay can be added
/// by reading `notifications` before subscribing when multi-node/replay pressure shows up.
pub async fn stream(
    State(hub): State<EventHub>,
    auth: AuthUser,
    headers: HeaderMap,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    if let Some(last_id) = headers.get("last-event-id").and_then(|v| v.to_str().ok()) {
        tracing::debug!(user_id = %auth.user_id, last_event_id = last_id, "sse reconnect requested");
    }

    let user_id = auth.user_id;
    let stream = BroadcastStream::new(hub.subscribe()).filter_map(move |message| match message {
        Ok(event) if event.user_id == user_id => {
            let data = serde_json::to_string(&event).unwrap_or_else(|_| "{}".to_string());
            Some(Ok(Event::default()
                .id(event.id)
                .event(event.kind)
                .data(data)))
        }
        Ok(_) => None,
        Err(tokio_stream::wrappers::errors::BroadcastStreamRecvError::Lagged(skipped)) => {
            let data =
                serde_json::json!({ "skipped": skipped, "reason": "client_lagged" }).to_string();
            Some(Ok(Event::default().event("sync.required").data(data)))
        }
    });

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(20))
            .text("keep-alive"),
    )
}
