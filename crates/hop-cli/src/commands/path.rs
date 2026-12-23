use hop_core::error::{HopError, Result};
use hop_core::resolve::resolve_name;
use hop_core::store::StoreFile;

pub fn run(store: &StoreFile, input: &str) -> Result<()> {
    let data = store.load()?;
    let (name, bookmark) = resolve_name(&data, input)?;

    if !bookmark.path.is_dir() {
        return Err(HopError::TargetMissing {
            name: name.to_string(),
            path: bookmark.path.clone(),
        });
    }

    println!("{}", bookmark.path.display());
    Ok(())
}
