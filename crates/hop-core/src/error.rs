use crate::name::NameError;
use std::path::PathBuf;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, HopError>;

#[derive(Debug, Error)]
pub enum HopError {
    #[error("invalid bookmark name '{name}': {source}")]
    InvalidName { name: String, source: NameError },

    #[error("bookmark '{0}' not found")]
    NotFound(String),

    #[error("'{prefix}' is ambiguous; matches: {}", .candidates.join(", "))]
    Ambiguous {
        prefix: String,
        candidates: Vec<String>,
    },

    #[error("bookmark '{0}' already exists (use --force to replace it)")]
    AlreadyExists(String),

    #[error("'{name}' points to a missing directory: {}", .path.display())]
    TargetMissing { name: String, path: PathBuf },

    #[error("not a directory: {}", .0.display())]
    NotADirectory(PathBuf),

    #[error("sync conflict at {}: {reason}", .path.display())]
    SyncConflict { path: PathBuf, reason: String },

    #[error("bookmark store is busy (another hop process is writing)")]
    StoreBusy,

    #[error("unsupported store version {found} (this hop understands up to {supported})")]
    UnsupportedVersion { found: u32, supported: u32 },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("invalid store JSON: {0}")]
    Json(#[from] serde_json::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_message_lists_candidates() {
        let e = HopError::Ambiguous {
            prefix: "term".into(),
            candidates: vec!["term2026-a".into(), "term2026-b".into()],
        };
        assert_eq!(
            e.to_string(),
            "'term' is ambiguous; matches: term2026-a, term2026-b"
        );
    }

    #[test]
    fn invalid_name_includes_reason() {
        let e = HopError::InvalidName {
            name: "Foo".into(),
            source: NameError::Uppercase {
                suggestion: "foo".into(),
            },
        };
        assert_eq!(
            e.to_string(),
            "invalid bookmark name 'Foo': names must be lowercase; try 'foo'"
        );
    }
}
