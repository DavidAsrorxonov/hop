use hop_core::error::{HopError, Result};
use hop_core::store::StoreFile;

fn print_tags(name: &str, tags: &[String]) {
    if tags.is_empty() {
        println!("Tags for '{name}': (none)");
    } else {
        println!("Tags for '{name}': {}", tags.join(", "));
    }
}

/// Add tags. Result is sorted and de-duplicated, so the file stays diff-friendly.
pub fn add(store: &StoreFile, name: &str, tags: &[String]) -> Result<()> {
    let result = store.update(|s| {
        let bookmark = s
            .bookmarks
            .get_mut(name)
            .ok_or_else(|| HopError::NotFound(name.to_string()))?;
        bookmark.tags.extend(tags.iter().cloned());
        bookmark.tags.sort();
        bookmark.tags.dedup();
        Ok(bookmark.tags.clone())
    })?;

    print_tags(name, &result);
    Ok(())
}

/// Remove tags. Tags that aren't present are ignored.
pub fn remove(store: &StoreFile, name: &str, tags: &[String]) -> Result<()> {
    let result = store.update(|s| {
        let bookmark = s
            .bookmarks
            .get_mut(name)
            .ok_or_else(|| HopError::NotFound(name.to_string()))?;
        bookmark.tags.retain(|t| !tags.contains(t));
        Ok(bookmark.tags.clone())
    })?;

    print_tags(name, &result);
    Ok(())
}
