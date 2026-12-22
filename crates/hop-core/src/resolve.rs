use std::env;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::error::{HopError, Result};
use crate::model::{Bookmark, Store};

pub fn home_dir() -> Result<PathBuf> {
    env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| HopError::Io(io::Error::new(io::ErrorKind::NotFound, "HOME is not set")))
}

pub fn expand_tilde(input: &str, home: &Path) -> PathBuf {
    if input == "~" {
        home.to_path_buf()
    } else if let Some(rest) = input.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(input)
    }
}

fn lexical_clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn normalize_target(
    input: &str,
    cwd: &Path,
    home: &Path,
    keep_symlink: bool,
) -> Result<PathBuf> {
    let expanded = expand_tilde(input, home);
    let absolute = if expanded.is_absolute() {
        expanded
    } else {
        cwd.join(expanded)
    };

    if !absolute.is_dir() {
        return Err(HopError::NotADirectory(absolute));
    }

    if keep_symlink {
        Ok(lexical_clean(&absolute))
    } else {
        Ok(fs::canonicalize(&absolute)?)
    }
}

pub fn resolve_name<'a>(store: &'a Store, input: &str) -> Result<(&'a str, &'a Bookmark)> {
    if input.is_empty() {
        return Err(HopError::NotFound(String::new()));
    }

    if let Some((name, bookmark)) = store.bookmarks.get_key_value(input) {
        return Ok((name.as_str(), bookmark));
    }

    let mut matches = store
        .bookmarks
        .iter()
        .filter(|(name, bookmark)| !bookmark.archived && name.starts_with(input));

    match (matches.next(), matches.next()) {
        (None, _) => Err(HopError::NotFound(input.to_string())),
        (Some((name, bookmark)), None) => Ok((name.as_str(), bookmark)),
        (Some(first), Some(second)) => {
            // BTreeMap iterates in sorted order, so candidates come out sorted.
            let mut candidates = vec![first.0.clone(), second.0.clone()];
            candidates.extend(matches.map(|(name, _)| name.clone()));
            Err(HopError::Ambiguous {
                prefix: input.to_string(),
                candidates,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::now_utc;
    use tempfile::tempdir;

    fn store_with(entries: &[(&str, bool)]) -> Store {
        let mut store = Store::default();
        for (name, archived) in entries {
            let mut bookmark = Bookmark::new(PathBuf::from("/x"), now_utc());
            bookmark.archived = *archived;
            store.bookmarks.insert(name.to_string(), bookmark);
        }
        store
    }

    #[test]
    fn expand_tilde_cases() {
        let home = Path::new("/Users/alice");
        assert_eq!(expand_tilde("~", home), PathBuf::from("/Users/alice"));
        assert_eq!(
            expand_tilde("~/a/b", home),
            PathBuf::from("/Users/alice/a/b")
        );
        assert_eq!(expand_tilde("~bob/x", home), PathBuf::from("~bob/x"));
        assert_eq!(expand_tilde("/abs", home), PathBuf::from("/abs"));
        assert_eq!(expand_tilde("rel", home), PathBuf::from("rel"));
    }

    #[test]
    fn lexical_clean_removes_dot_and_dotdot() {
        assert_eq!(
            lexical_clean(Path::new("/a/./b/../c")),
            PathBuf::from("/a/c")
        );
        assert_eq!(lexical_clean(Path::new("/a/..")), PathBuf::from("/"));
    }

    #[test]
    fn normalizes_relative_dot_and_tilde() {
        let tmp = tempdir().unwrap();
        fs::create_dir(tmp.path().join("proj")).unwrap();
        let canon_proj = fs::canonicalize(tmp.path().join("proj")).unwrap();
        let canon_tmp = fs::canonicalize(tmp.path()).unwrap();
        let (cwd, home) = (tmp.path(), tmp.path());

        assert_eq!(
            normalize_target("proj", cwd, home, false).unwrap(),
            canon_proj
        );
        assert_eq!(
            normalize_target("~/proj", cwd, home, false).unwrap(),
            canon_proj
        );
        assert_eq!(normalize_target(".", cwd, home, false).unwrap(), canon_tmp);
        assert_eq!(
            normalize_target("proj/../proj", cwd, home, true).unwrap(),
            tmp.path().join("proj")
        );
    }

    #[test]
    fn rejects_missing_and_non_directories() {
        let tmp = tempdir().unwrap();
        fs::write(tmp.path().join("file.txt"), "x").unwrap();
        let (cwd, home) = (tmp.path(), tmp.path());

        assert!(matches!(
            normalize_target("file.txt", cwd, home, false),
            Err(HopError::NotADirectory(_))
        ));
        assert!(matches!(
            normalize_target("missing", cwd, home, false),
            Err(HopError::NotADirectory(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_resolution_is_configurable() {
        let tmp = tempdir().unwrap();
        let real = tmp.path().join("real");
        let link = tmp.path().join("link");
        fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let resolved = normalize_target("link", tmp.path(), tmp.path(), false).unwrap();
        assert_eq!(resolved, fs::canonicalize(&real).unwrap());

        let kept = normalize_target("link", tmp.path(), tmp.path(), true).unwrap();
        assert_eq!(kept, link);
    }

    #[test]
    fn exact_match_beats_prefix() {
        let store = store_with(&[("term", false), ("term2026", false)]);
        assert_eq!(resolve_name(&store, "term").unwrap().0, "term");
    }

    #[test]
    fn unique_prefix_resolves() {
        let store = store_with(&[("term2026-test", false), ("notes", false)]);
        assert_eq!(
            resolve_name(&store, "term2026-t").unwrap().0,
            "term2026-test"
        );
    }

    #[test]
    fn ambiguous_prefix_lists_sorted_candidates() {
        let store = store_with(&[("term2026-test", false), ("term2026-final", false)]);
        match resolve_name(&store, "term2026") {
            Err(HopError::Ambiguous { prefix, candidates }) => {
                assert_eq!(prefix, "term2026");
                assert_eq!(candidates, ["term2026-final", "term2026-test"]);
            }
            other => panic!("expected Ambiguous, got {other:?}"),
        }
    }

    #[test]
    fn not_found_and_empty_input() {
        let store = store_with(&[("notes", false)]);
        assert!(matches!(
            resolve_name(&store, "zzz"),
            Err(HopError::NotFound(n)) if n == "zzz"
        ));
        assert!(matches!(
            resolve_name(&store, ""),
            Err(HopError::NotFound(_))
        ));
    }

    #[test]
    fn archived_only_resolves_by_exact_name() {
        let store = store_with(&[("old-proj", true)]);
        assert_eq!(resolve_name(&store, "old-proj").unwrap().0, "old-proj");
        assert!(matches!(
            resolve_name(&store, "old"),
            Err(HopError::NotFound(_))
        ));
    }
}
