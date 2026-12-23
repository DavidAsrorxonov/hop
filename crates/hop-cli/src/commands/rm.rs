use hop_core::error::{HopError, Result};
use hop_core::store::StoreFile;

pub fn run(store: &StoreFile, name: &str) -> Result<()> {
    store.update(|s| {
        s.bookmarks
            .remove(name)
            .map(|_| ())
            .ok_or_else(|| HopError::NotFound(name.to_string()))
    })?;

    println!("Removed '{name}'");
    Ok(())
}
