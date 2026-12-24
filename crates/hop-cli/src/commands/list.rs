use hop_core::error::Result;
use hop_core::model::Bookmark;
use hop_core::store::StoreFile;
use serde_json::Value;

pub fn run(
    store: &StoreFile,
    all: bool,
    names_only: bool,
    json: bool,
    tag: Option<&str>,
) -> Result<()> {
    let data = store.load()?;
    let items: Vec<(&String, &Bookmark)> = data
        .bookmarks
        .iter()
        .filter(|(_, bookmark)| all || !bookmark.archived)
        // `tag` is an Option: no tag given means "keep everything".
        .filter(|(_, bookmark)| {
            tag.iter()
                .all(|t| bookmark.tags.iter().any(|x| x.as_str() == *t))
        })
        .collect();

    if json {
        return print_json(&items);
    }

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
        let mut line = format!("{name:<width$}  {}", bookmark.path.display());
        if !bookmark.tags.is_empty() {
            let tags: Vec<String> = bookmark.tags.iter().map(|t| format!("#{t}")).collect();
            line.push_str("  ");
            line.push_str(&tags.join(" "));
        }
        if bookmark.archived {
            line.push_str("  [archived]");
        }
        println!("{line}");
    }
    Ok(())
}

fn print_json(items: &[(&String, &Bookmark)]) -> Result<()> {
    let mut values = Vec::with_capacity(items.len());
    for (name, bookmark) in items {
        let mut value = serde_json::to_value(bookmark)?;
        if let Some(object) = value.as_object_mut() {
            object.insert("name".to_string(), Value::String((*name).clone()));
        }
        values.push(value);
    }
    println!("{}", serde_json::to_string_pretty(&Value::Array(values))?);
    Ok(())
}
