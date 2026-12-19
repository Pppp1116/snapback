#![allow(incomplete_features)]
#![feature(os_str_slice)]
#![feature(random)]

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use clap::Parser;
use small_helpers::error::Result;

use crate::items::backupper::Backup;
use crate::small_helpers::config::Config;
use crate::small_helpers::tmp::validate_file_name;

mod io;
mod items;
mod small_helpers;

#[derive(Debug, Parser)]
#[command(arg_required_else_help = true)]
#[command(version, about = "A local backup engine for linux")]
enum Commands {
    #[command(alias = "backup")]
    New {
        to_backup: Option<PathBuf>,
    },
    Restore {
        name: OsString,
    },
    Inspect {
        name: OsString,
    },
    List,
    Remove {
        name: OsString,
    },
    Update {
        path: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let commands = Commands::parse();
    let config = Config::open()?;
    let backup = Backup::new(&config)?;
    run(&commands, &backup)
}

#[inline]
fn run(commands: &Commands, backup: &Backup) -> Result<()> {
    match commands {
        Commands::New { to_backup } => {
            let to_backup = to_backup.as_deref().unwrap_or(Path::new("."));
            let to_backup = fs::canonicalize(to_backup)?;
            let file_type = to_backup.metadata()?.file_type();

            if file_type.is_dir() {
                backup.backup_folder(&to_backup)?;
            }

            backup.backup_file(&to_backup)?;
        }

        Commands::Restore { name } => {
            validate_file_name(name)?;
            backup.restore_file(name)?;
        }
        Commands::Inspect { name } => {
            validate_file_name(name)?;
            backup.inspect(name)?
        }
        Commands::List => {
            backup.list()?;
        }
        Commands::Remove { name } => {
            backup.delete(name, std::io::stdin())?;
        }
        Commands::Update { path } => {
            let path = match path {
                Some(p) => p,
                None => &std::env::current_dir()?,
            };

            if path.is_dir() {
                backup.update_folder(path)?;
            } else if path.is_file() {
                backup.backup_file(path)?;
            } else if path.is_symlink() {
                backup.backup_symlink(path)?;
            } else {
                println!("unsuported file {}", path.display())
            }
        }
    }
    Ok(())
}
