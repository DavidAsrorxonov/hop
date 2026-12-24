mod commands;
mod shell;

use std::env;
use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser, Subcommand};
use hop_core::error::{HopError, Result};
use hop_core::name;
use hop_core::store::StoreFile;

use shell::Shell;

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
        /// Print a JSON array instead of a table
        #[arg(long, conflicts_with = "names")]
        json: bool,
        /// Only bookmarks that have this tag
        #[arg(long)]
        tag: Option<String>,
    },
    /// Print the directory a bookmark points to
    Path { name: String },
    /// Same as `path`; used by the shell wrapper
    Go { name: String },
    /// Add tags to a bookmark
    Tag {
        name: String,
        #[arg(required = true, value_parser = parse_tag)]
        tags: Vec<String>,
    },
    /// Remove tags from a bookmark
    Untag {
        name: String,
        #[arg(required = true)]
        tags: Vec<String>,
    },
    /// Hide a bookmark from `list` (exact name still jumps to it)
    Archive { name: String },
    /// Make an archived bookmark active again
    Unarchive { name: String },
    /// Print shell integration (wrapper + completion) for zsh or bash
    Init {
        /// Target shell (default: detected from $SHELL)
        shell: Option<Shell>,
    },
}

/// clap `value_parser`: invalid names become usage errors (exit code 2).
fn parse_name(input: &str) -> std::result::Result<String, String> {
    name::validate(input)
        .map(|_| input.to_string())
        .map_err(|e| e.to_string())
}

/// Same for tags (reserved words are fine as tags).
fn parse_tag(input: &str) -> std::result::Result<String, String> {
    name::validate_tag(input)
        .map(|_| input.to_string())
        .map_err(|e| e.to_string())
}

/// Print the integration snippet, or exit 2 if the shell can't be determined.
fn init(shell: Option<Shell>) {
    let shell = shell.or_else(|| Shell::detect(env::var("SHELL").ok().as_deref()));
    match shell {
        Some(shell) => print!("{}", shell.script()),
        None => Cli::command()
            .error(
                ErrorKind::MissingRequiredArgument,
                "could not detect your shell from $SHELL; run `hop init zsh` or `hop init bash`",
            )
            .exit(),
    }
}

fn run(cli: Cli) -> Result<()> {
    if let Cmd::Init { shell } = cli.command {
        init(shell);
        return Ok(());
    }

    let store = StoreFile::from_env()?;
    match cli.command {
        Cmd::Add {
            name,
            path,
            force,
            keep_symlinks,
        } => commands::add::run(&store, &name, &path, force, keep_symlinks),
        Cmd::Rm { name } => commands::rm::run(&store, &name),
        Cmd::List {
            all,
            names,
            json,
            tag,
        } => commands::list::run(&store, all, names, json, tag.as_deref()),
        Cmd::Path { name } | Cmd::Go { name } => commands::path::run(&store, &name),
        Cmd::Tag { name, tags } => commands::tag::add(&store, &name, &tags),
        Cmd::Untag { name, tags } => commands::tag::remove(&store, &name, &tags),
        Cmd::Archive { name } => commands::archive::set(&store, &name, true),
        Cmd::Unarchive { name } => commands::archive::set(&store, &name, false),
        Cmd::Init { .. } => unreachable!("handled above"),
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
