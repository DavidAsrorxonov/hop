mod commands;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use hop_core::error::{HopError, Result};
use hop_core::name;
use hop_core::store::StoreFile;

#[derive(Parser)]
#[command(
    name = "hop",
    version,
    about = "Named directory bookmarks for your shell",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Bookmark a directory under a name
    Add {
        /// Bookmark name (lowercase letters, digits, '.', '_', '-')
        #[arg(value_parser = parse_name)]
        name: String,
        /// Directory to bookmark (default: current directory)
        #[arg(default_value = ".")]
        path: String,
        /// Replace an existing bookmark
        #[arg(long)]
        force: bool,
        /// Store the path without resolving symlinks
        #[arg(long)]
        keep_symlinks: bool,
    },
    /// Remove a bookmark (never deletes the directory)
    Rm { name: String },
    /// List bookmarks
    List {
        /// Include archived bookmarks
        #[arg(long)]
        all: bool,
        /// Print names only, one per line
        #[arg(long)]
        names: bool,
    },
    /// Print the directory a bookmark points to
    Path { name: String },
    /// Same as `path`; used by the shell wrapper
    Go { name: String },
}

/// clap `value_parser`: invalid names become usage errors (exit code 2).
fn parse_name(input: &str) -> std::result::Result<String, String> {
    name::validate(input)
        .map(|_| input.to_string())
        .map_err(|e| e.to_string())
}

fn run(cli: Cli) -> Result<()> {
    let store = StoreFile::from_env()?;
    match cli.command {
        Cmd::Add {
            name,
            path,
            force,
            keep_symlinks,
        } => commands::add::run(&store, &name, &path, force, keep_symlinks),
        Cmd::Rm { name } => commands::rm::run(&store, &name),
        Cmd::List { all, names } => commands::list::run(&store, all, names),
        Cmd::Path { name } | Cmd::Go { name } => commands::path::run(&store, &name),
    }
}

fn exit_code(err: &HopError) -> u8 {
    match err {
        HopError::InvalidName { .. } => 2,
        HopError::NotFound(_) => 3,
        HopError::TargetMissing { .. }
        | HopError::NotADirectory(_)
        | HopError::SyncConflict { .. } => 4,
        HopError::Ambiguous { .. } => 5,
        _ => 1,
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("hop: {err}");
            if let HopError::TargetMissing { name, .. } = &err {
                eprintln!("hint: run `hop doctor`, or `hop rm {name}` / `hop add --force {name} <new-path>`");
            }
            ExitCode::from(exit_code(&err))
        }
    }
}
