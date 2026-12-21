//! Bookmark name validation (spec §5.1).

use thiserror::Error;

/// Maximum length of a bookmark name, in bytes (names are ASCII-only).
pub const MAX_LEN: usize = 64;

/// Names that collide with subcommands and can never be bookmarks.
pub const RESERVED: &[&str] = &[
    "add",
    "rm",
    "list",
    "path",
    "go",
    "sync",
    "doctor",
    "init",
    "tag",
    "untag",
    "archive",
    "unarchive",
    "touch",
    "help",
    "version",
];

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NameError {
    #[error("name cannot be empty")]
    Empty,

    #[error("name is too long ({len} bytes, max {})", MAX_LEN)]
    TooLong { len: usize },

    #[error("name must start with a lowercase letter or digit, found '{0}'")]
    InvalidStart(char),

    #[error("invalid character '{0}' (allowed: a-z, 0-9, '.', '_', '-')")]
    InvalidChar(char),

    #[error("names must be lowercase; try '{suggestion}'")]
    Uppercase { suggestion: String },

    #[error("'{0}' is a reserved command name")]
    Reserved(String),
}

pub fn is_reserved(name: &str) -> bool {
    RESERVED.contains(&name)
}

pub fn validate(name: &str) -> Result<(), NameError> {
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.len() > MAX_LEN {
        return Err(NameError::TooLong { len: name.len() });
    }

    let lower = name.to_ascii_lowercase();
    if lower != name {
        validate(&lower)?;
        return Err(NameError::Uppercase { suggestion: lower });
    }

    for (i, c) in name.chars().enumerate() {
        let ok =
            c.is_ascii_lowercase() || c.is_ascii_digit() || (i > 0 && matches!(c, '.' | '_' | '-'));
        if !ok {
            return Err(if i == 0 {
                NameError::InvalidStart(c)
            } else {
                NameError::InvalidChar(c)
            });
        }
    }

    if is_reserved(name) {
        return Err(NameError::Reserved(name.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_names() {
        for n in ["a", "term2026-test", "my.proj_1", "0day", "a-b_c.d"] {
            assert_eq!(validate(n), Ok(()), "{n} should be valid");
        }
    }

    #[test]
    fn rejects_empty() {
        assert_eq!(validate(""), Err(NameError::Empty));
    }

    #[test]
    fn length_limit_is_64() {
        assert_eq!(validate(&"a".repeat(64)), Ok(()));
        assert_eq!(
            validate(&"a".repeat(65)),
            Err(NameError::TooLong { len: 65 })
        );
    }

    #[test]
    fn rejects_bad_start() {
        assert_eq!(validate("-x"), Err(NameError::InvalidStart('-')));
        assert_eq!(validate(".x"), Err(NameError::InvalidStart('.')));
        assert_eq!(validate("_x"), Err(NameError::InvalidStart('_')));
        assert_eq!(validate(".."), Err(NameError::InvalidStart('.')));
    }

    #[test]
    fn rejects_bad_chars() {
        assert_eq!(validate("a/b"), Err(NameError::InvalidChar('/')));
        assert_eq!(validate("a b"), Err(NameError::InvalidChar(' ')));
        assert_eq!(validate("café"), Err(NameError::InvalidChar('é')));
    }

    #[test]
    fn rejects_uppercase_with_suggestion() {
        assert_eq!(
            validate("Term2026"),
            Err(NameError::Uppercase {
                suggestion: "term2026".to_string()
            })
        );

        assert_eq!(validate("Foo bar"), Err(NameError::InvalidChar(' ')));
    }

    #[test]
    fn rejects_every_reserved_word() {
        for r in RESERVED {
            assert_eq!(
                validate(r),
                Err(NameError::Reserved(r.to_string())),
                "{r} should be reserved"
            );
        }
    }
}
