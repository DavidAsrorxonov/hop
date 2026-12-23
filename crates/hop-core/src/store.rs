//! On-disk store: locking, loading and atomic saving

use std::env;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use fs2::FileExt;

use crate::error::{HopError, Result};
use crate::model::{Store, CURRENT_VERSION};
use crate::resolve::home_dir;

const DATA_FILE: &str = "bookmarks.json";
const LOCK_FILE: &str = "bookmarks.lock";
const BACKUP_FILE: &str = "bookmarks.json.bak";
const DEFAULT_LOCK_TIMEOUT: Duration = Duration::from_secs(2);
const LOCK_POLL: Duration = Duration::from_millis(10);

/// `$XDG_CONFIG_HOME/hop`, else `$HOME/.config/hop`.
///
/// Resolved by hand on purpose by using `dirs::config_dir()` which returns
/// `~/Library/Applications Support` on macOS. A relative or empty
/// `XDG_CONFIG_HOME` is ignored as the XDG spec requires.
pub fn config_dir_from(xdg: Option<OsString>, home: &Path) -> PathBuf {
    match xdg.map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => dir.join("hop"),
        _ => home.join(".config").join("hop"),
    }
}

pub fn config_dir() -> Result<PathBuf> {
    Ok(config_dir_from(
        env::var_os("XDG_CONFIG_HOME"),
        &home_dir()?,
    ))
}

struct LockGuard {
    _file: File,
}

#[derive(Debug, Clone)]
pub struct StoreFile {
    dir: PathBuf,
    lock_timeout: Duration,
}

impl StoreFile {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            lock_timeout: DEFAULT_LOCK_TIMEOUT,
        }
    }

    pub fn from_env() -> Result<Self> {
        Ok(Self::new(config_dir()?))
    }

    pub fn with_lock_timeout(mut self, timeout: Duration) -> Self {
        self.lock_timeout = timeout;
        self
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn data_path(&self) -> PathBuf {
        self.dir.join(DATA_FILE)
    }

    pub fn lock_path(&self) -> PathBuf {
        self.dir.join(LOCK_FILE)
    }

    pub fn backup_path(&self) -> PathBuf {
        self.dir.join(BACKUP_FILE)
    }

    pub fn load(&self) -> Result<Store> {
        let text = match fs::read_to_string(self.data_path()) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Store::default()),
            Err(e) => return Err(e.into()),
        };

        let store: Store = serde_json::from_str(&text)?;
        if store.version > CURRENT_VERSION {
            return Err(HopError::UnsupportedVersion {
                found: store.version,
                supported: CURRENT_VERSION,
            });
        }
        Ok(store)
    }

    /// One locked read-modify-write cycle.
    ///
    /// If `f` returns an error, nothing is written. A corrupt store file
    /// makes this fail before `f` runs, so it is never overwritten.
    pub fn update<T>(&self, f: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
        let _guard = self.acquire_lock()?;
        let mut store = self.load()?; // re-read AFTER taking the lock
        let out = f(&mut store)?;
        self.save(&store)?;
        Ok(out)
    }

    fn acquire_lock(&self) -> Result<LockGuard> {
        fs::create_dir_all(&self.dir)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.lock_path())?;

        let deadline = Instant::now() + self.lock_timeout;
        loop {
            match file.try_lock_exclusive() {
                Ok(()) => return Ok(LockGuard { _file: file }),
                Err(e) if e.kind() == fs2::lock_contended_error().kind() => {
                    if Instant::now() >= deadline {
                        return Err(HopError::StoreBusy);
                    }
                    thread::sleep(LOCK_POLL);
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// Atomic save: temp file -> fsync -> rename -> fsync directory.
    fn save(&self, store: &Store) -> Result<()> {
        let data = self.data_path();
        let tmp = self
            .dir
            .join(format!("{DATA_FILE}.tmp.{}", std::process::id()));

        let mut json = serde_json::to_string_pretty(store)?;
        json.push('\n');

        if let Err(e) = write_synced(&tmp, json.as_bytes()) {
            let _ = fs::remove_file(&tmp);
            return Err(e.into());
        }

        // Keep one generation of backup (best effort, never blocks a save).
        if data.exists() {
            let _ = fs::copy(&data, self.backup_path());
        }

        if let Err(e) = fs::rename(&tmp, &data) {
            let _ = fs::remove_file(&tmp);
            return Err(e.into());
        }

        // Best effort: make the rename itself durable.
        if let Ok(dir) = File::open(&self.dir) {
            let _ = dir.sync_all();
        }
        Ok(())
    }
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{now_utc, Bookmark};
    use tempfile::{tempdir, TempDir};

    fn setup() -> (TempDir, PathBuf, StoreFile) {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("hop");
        let store_file = StoreFile::new(dir.clone());
        (tmp, dir, store_file)
    }

    fn add(store_file: &StoreFile, name: &str) -> Result<()> {
        store_file.update(|store| {
            store.bookmarks.insert(
                name.to_string(),
                Bookmark::new(PathBuf::from("/x"), now_utc()),
            );
            Ok(())
        })
    }

    #[test]
    fn config_dir_resolution() {
        let home = Path::new("/Users/alice");
        let fallback = PathBuf::from("/Users/alice/.config/hop");

        assert_eq!(config_dir_from(None, home), fallback);
        assert_eq!(
            config_dir_from(Some("/xdg".into()), home),
            PathBuf::from("/xdg/hop")
        );
        assert_eq!(config_dir_from(Some("".into()), home), fallback);
        assert_eq!(config_dir_from(Some("relative".into()), home), fallback);
    }

    #[test]
    fn missing_file_loads_as_empty_store() {
        let (_tmp, _dir, store_file) = setup();
        assert_eq!(store_file.load().unwrap(), Store::default());
    }

    #[test]
    fn update_creates_dir_and_writes_pretty_json() {
        let (_tmp, _dir, store_file) = setup();
        add(&store_file, "a").unwrap();

        let text = fs::read_to_string(store_file.data_path()).unwrap();
        assert!(text.starts_with("{\n  \"version\": 1,"));
        assert!(text.ends_with('\n'));
        assert!(store_file.load().unwrap().bookmarks.contains_key("a"));
    }

    #[test]
    fn closure_error_writes_nothing() {
        let (_tmp, _dir, store_file) = setup();
        let result: Result<()> = store_file.update(|_| Err(HopError::NotFound("x".into())));
        assert!(matches!(result, Err(HopError::NotFound(_))));
        assert!(!store_file.data_path().exists());
    }

    #[test]
    fn refuses_newer_store_version() {
        let (_tmp, dir, store_file) = setup();
        fs::create_dir_all(&dir).unwrap();
        fs::write(store_file.data_path(), r#"{"version":99,"bookmarks":{}}"#).unwrap();

        assert!(matches!(
            store_file.load(),
            Err(HopError::UnsupportedVersion {
                found: 99,
                supported: 1
            })
        ));
    }

    #[test]
    fn corrupt_file_is_reported_and_never_overwritten() {
        let (_tmp, dir, store_file) = setup();
        fs::create_dir_all(&dir).unwrap();
        fs::write(store_file.data_path(), "not json").unwrap();

        assert!(matches!(store_file.load(), Err(HopError::Json(_))));
        assert!(matches!(add(&store_file, "a"), Err(HopError::Json(_))));
        assert_eq!(
            fs::read_to_string(store_file.data_path()).unwrap(),
            "not json"
        );
    }

    #[test]
    fn keeps_one_backup_and_no_temp_files() {
        let (_tmp, dir, store_file) = setup();
        add(&store_file, "a").unwrap();
        add(&store_file, "b").unwrap();

        let backup: Store =
            serde_json::from_str(&fs::read_to_string(store_file.backup_path()).unwrap()).unwrap();
        assert_eq!(backup.bookmarks.len(), 1);
        assert_eq!(store_file.load().unwrap().bookmarks.len(), 2);

        let mut names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["bookmarks.json", "bookmarks.json.bak", "bookmarks.lock"]
        );
    }

    #[test]
    fn second_writer_gets_store_busy() {
        let (_tmp, _dir, store_file) = setup();
        let impatient = store_file
            .clone()
            .with_lock_timeout(Duration::from_millis(100));

        store_file
            .update(|_| {
                // Lock is held here, so a second writer must time out.
                let inner: Result<()> = impatient.update(|_| Ok(()));
                assert!(matches!(inner, Err(HopError::StoreBusy)));
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn concurrent_updates_lose_nothing() {
        let (_tmp, _dir, store_file) = setup();
        let store_file = store_file.with_lock_timeout(Duration::from_secs(30));

        let handles: Vec<_> = (0..8)
            .map(|t| {
                let store_file = store_file.clone();
                thread::spawn(move || {
                    for i in 0..5 {
                        add(&store_file, &format!("t{t}-{i}")).unwrap();
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }

        assert_eq!(store_file.load().unwrap().bookmarks.len(), 40);
    }
}
