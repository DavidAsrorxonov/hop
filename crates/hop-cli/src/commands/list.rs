use hop_core::error::Result;
use hop_core::store::StoreFile;

pub fn run(store: &StoreFile, all: bool, names_only: bool) -> Result<()> {
    let data = store.load()?;
    let items: Vec<_> = data
        .bookmarks
        .iter()
        .filter(|(_, bookmark)| all || !bookmark.archived)
        .collect();

    if names_only {
        for (name, _) in items {
            println!("{name}");
        }
        return Ok(());
    }

    if items.is_empty() {
        eprintln!("No bookmarks yet. Add one with: hop add <name> [path]");
        return Ok(());
    }

    let width = items.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    for (name, bookmark) in items {
        let suffix = if bookmark.archived {
            "  [archived]"
        } else {
            ""
        };
        println!("{name:<width$}  {}{suffix}", bookmark.path.display());
    }
    Ok(())
}
