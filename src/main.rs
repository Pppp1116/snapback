#![allow(incomplete_features)]
#![feature(random)]

use std::fs;
use std::path::PathBuf;

use clap::Parser;
use small_helpers::error::Result;

use crate::items::backupper::Backup;
use crate::small_helpers::config::Config;
use crate::small_helpers::tmp::validate_file_name;

mod io;
mod items;
mod small_helpers;

#[derive(Debug, Parser)]
#[command(version, about = "A local backup engine for linux")]
enum Commands {
    #[command(alias = "backup")]
    New {
        to_backup: Option<PathBuf>,
    },
    Restore {
        name: String,
    },
    Inspect {
        name: String,
    },
    List,
}

fn main() -> Result<()> {
    let commands = Commands::parse();
    let config = Config::open()?;
    let backup = Backup::new(&config)?;

    match commands {
        Commands::New { to_backup } => {
            let to_backup = to_backup.unwrap_or(std::env::current_dir()?);
            let to_backup = fs::canonicalize(to_backup)?;

            if !to_backup.is_file() {
                eprintln!("{} is not a file", to_backup.display());
            }
            backup.backup_file(&to_backup)?;
        }
        Commands::Restore { name } => {
            validate_file_name(&name)?;
            backup.restore_file(name)?;
        }
        Commands::Inspect { name } => {
            validate_file_name(&name)?;
            backup.inspect(name)?
        }
        Commands::List => {
            backup.list()?;
        }
    }
    Ok(())
}
