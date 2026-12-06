use thiserror::Error;

/// Common errors shared across BIGD crates.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Metadata error for {path}: {message}")]
    Metadata { path: String, message: String },

    #[error("Playback error: {0}")]
    Playback(String),
}

pub type Result<T> = std::result::Result<T, AppError>;
