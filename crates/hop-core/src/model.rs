use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;

pub const CURRENT_VERSION: u32 = 1;
pub const DEFAULT_SYNC_DIR: &str = "~/hop";

fn default_sync_dir() -> String {
    DEFAULT_SYNC_DIR.to_string()
}

pub fn now_utc() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc();
    now.replace_nanosecond(0).unwrap_or(now)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    pub path: PathBuf,

    #[serde(default)]
    pub tags: Vec<String>,

    #[serde(default)]
    pub archived: bool,

    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,

    #[serde(default, with = "time::serde::rfc3339::option")]
    pub last_used_at: Option<OffsetDateTime>,

    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Bookmark {
    pub fn new(path: PathBuf, created_at: OffsetDateTime) -> Self {
        Self {
            path,
            tags: Vec::new(),
            archived: false,
            created_at,
            last_used_at: None,
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Store {
    pub version: u32,
    #[serde(default = "default_sync_dir")]
    pub sync_dir: String,

    #[serde(default)]
    pub bookmarks: BTreeMap<String, Bookmark>,

    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            sync_dir: default_sync_dir(),
            bookmarks: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::format_description::well_known::Rfc3339;

    const SPEC_JSON: &str = r#"{
      "version": 1,
      "sync_dir": "~/hop",
      "bookmarks": {
        "term2026-test": {
          "path": "/Users/alice/Desktop/Workspace/Projects/Unit/Integrate/Term2026/test",
          "tags": ["term2026", "integrate"],
          "archived": false,
          "created_at": "2026-12-21T09:00:00Z",
          "last_used_at": null
        }
      }
    }"#;

    #[test]
    fn default_store_is_v1() {
        let store = Store::default();
        assert_eq!(store.version, CURRENT_VERSION);
        assert_eq!(store.sync_dir, "~/hop");
        assert!(store.bookmarks.is_empty());
    }

    #[test]
    fn parses_spec_example_and_round_trips() {
        let store: Store = serde_json::from_str(SPEC_JSON).unwrap();
        let bm = &store.bookmarks["term2026-test"];
        assert_eq!(bm.tags, ["term2026", "integrate"]);
        assert_eq!(
            bm.created_at,
            OffsetDateTime::parse("2026-12-21T09:00:00Z", &Rfc3339).unwrap()
        );
        assert!(bm.last_used_at.is_none());

        let json = serde_json::to_string(&store).unwrap();
        assert!(json.contains("\"created_at\":\"2026-12-21T09:00:00Z\""));
        let again: Store = serde_json::from_str(&json).unwrap();
        assert_eq!(again, store);
    }

    #[test]
    fn missing_optional_fields_use_defaults() {
        let json =
            r#"{"version":1,"bookmarks":{"a":{"path":"/x","created_at":"2026-12-21T09:00:00Z"}}}"#;
        let store: Store = serde_json::from_str(json).unwrap();
        assert_eq!(store.sync_dir, DEFAULT_SYNC_DIR);
        let bm = &store.bookmarks["a"];
        assert!(bm.tags.is_empty());
        assert!(!bm.archived);
        assert!(bm.last_used_at.is_none());
    }

    #[test]
    fn preserves_unknown_fields() {
        let json = r#"{"version":1,"theme":"dark","bookmarks":{"a":{"path":"/x","created_at":"2026-12-21T09:00:00Z","color":"red"}}}"#;
        let store: Store = serde_json::from_str(json).unwrap();
        let out = serde_json::to_string(&store).unwrap();
        assert!(out.contains("\"theme\":\"dark\""));
        assert!(out.contains("\"color\":\"red\""));
    }

    #[test]
    fn bookmarks_serialize_in_sorted_order() {
        let mut store = Store::default();
        for name in ["b", "a", "c"] {
            store.bookmarks.insert(
                name.to_string(),
                Bookmark::new(PathBuf::from("/x"), now_utc()),
            );
        }
        let out = serde_json::to_string(&store).unwrap();
        let a = out.find("\"a\"").unwrap();
        let b = out.find("\"b\"").unwrap();
        let c = out.find("\"c\"").unwrap();
        assert!(a < b && b < c);
    }
}
