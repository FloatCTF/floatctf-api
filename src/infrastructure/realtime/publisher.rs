//! EventPublisher trait and in-process implementations.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::Utc;
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

/// Platform-wide real-time event envelope.
///
/// Must never contain full flags, WireGuard keys, or internal tokens.
#[derive(Debug, Clone, Serialize)]
pub struct RealtimeEvent {
    pub event_id: Uuid,
    pub sequence: Option<u64>,
    /// Event type, e.g. `attack.success`, `score.changed`.
    #[serde(rename = "type")]
    pub event_type: String,
    pub occurred_at: String,
    pub payload: Value,
}

impl RealtimeEvent {
    pub fn new(event_id: Uuid, event_type: impl Into<String>, payload: Value) -> Self {
        Self {
            event_id,
            sequence: None,
            event_type: event_type.into(),
            occurred_at: Utc::now().to_rfc3339(),
            payload,
        }
    }

    pub fn with_sequence(mut self, sequence: u64) -> Self {
        self.sequence = Some(sequence);
        self
    }
}

#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, event: RealtimeEvent) -> anyhow::Result<()>;
}

/// Discards all events (default until a WS hub is wired).
pub struct NoopEventPublisher;

#[async_trait]
impl EventPublisher for NoopEventPublisher {
    async fn publish(&self, _event: RealtimeEvent) -> anyhow::Result<()> {
        Ok(())
    }
}

/// Records published events for tests.
#[derive(Default, Clone)]
pub struct RecordingEventPublisher {
    events: Arc<Mutex<Vec<RealtimeEvent>>>,
}

impl RecordingEventPublisher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> Vec<RealtimeEvent> {
        self.events.lock().expect("lock").clone()
    }

    pub fn clear(&self) {
        self.events.lock().expect("lock").clear();
    }
}

#[async_trait]
impl EventPublisher for RecordingEventPublisher {
    async fn publish(&self, event: RealtimeEvent) -> anyhow::Result<()> {
        self.events.lock().expect("lock").push(event);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn recording_publisher_keeps_events() {
        let pub_ = RecordingEventPublisher::new();
        let id = Uuid::nil();
        pub_.publish(RealtimeEvent::new(id, "score.changed", json!({"delta": 1})))
            .await
            .unwrap();
        let snap = pub_.snapshot();
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[0].event_type, "score.changed");
        assert!(snap[0].payload.get("delta").is_some());
    }

    #[tokio::test]
    async fn noop_publisher_succeeds() {
        NoopEventPublisher
            .publish(RealtimeEvent::new(Uuid::nil(), "test", json!({})))
            .await
            .unwrap();
    }
}
