pub mod error;
pub mod models;

pub use error::{AppError, Result};
pub use models::{
    aggregate_albums, aggregate_artists, format_duration, Album, Artist, PlaybackState,
    PlaybackStatus, Track, TrackMetadata,
};
