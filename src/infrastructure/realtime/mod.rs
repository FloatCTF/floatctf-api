//! Real-time event publishing (WebSocket / noop / test recording).

pub mod publisher;

pub use publisher::{
    BroadcastEventPublisher, EventPublisher, NoopEventPublisher, RealtimeEvent,
    RecordingEventPublisher,
};
