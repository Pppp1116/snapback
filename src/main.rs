#![allow(incomplete_features)]
#![feature(os_str_slice)]
#![feature(random)]

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use rustix;
use rustix::fs::{CWD, RenameFlags};
use small_helpers::error::Result;

use crate::items::backupper::Backup;
use crate::small_helpers::config::{
    Config, Initialized, MAX_COMPRESSION_LEVEL, MIN_COMPRESSION_LEVEL,
};
use crate::small_helpers::error::SnapError;
use crate::small_helpers::tmp::validate_file_name;

mod io;
mod items;
mod small_helpers;

#[derive(Debug, Clone, Subcommand)]
enum ConfigCommand {
    #[command(alias = "dir")]
    ShowDir,
    #[command(alias = "set")]
    SetPath {
        path: PathBuf,
        #[arg(short = 'm', long = "move")]
        moving: bool,
    },
    SetCompressionLevel {
        #[arg(
            value_parser = clap::value_parser!(i32).range(i64::from(MIN_COMPRESSION_LEVEL)..=i64::from(MAX_COMPRESSION_LEVEL)),
            allow_negative_numbers = true
        )]
        level: i32,
    },
}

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
    Config {
        #[command(subcommand)]
        inst: ConfigCommand,
    },
}

fn main() -> Result<()> {
    let commands = Commands::parse();
    let config = Config::open()?;
    let backup = Backup::new(&config)?;
    //this clone is safe since this is a CI tool and u cant do 2 commands for the same run
    run(&commands, &backup, config.clone())
}

#[inline]
fn run(commands: &Commands, backup: &Backup, mut config: Config<Initialized>) -> Result<()> {
    match commands {
        Commands::New { to_backup } => {
            let to_backup = to_backup.as_deref().unwrap_or(Path::new("."));
            let to_backup = fs::canonicalize(to_backup)?;
            let file_type = to_backup.metadata()?.file_type();

            if file_type.is_dir() {
                backup.backup_folder(&to_backup)?;
            } else if file_type.is_file() {
                backup.backup_file(&to_backup)?;
            } else if file_type.is_symlink() {
                backup.backup_symlink(&to_backup)?;
            } else {
                println!("unsuported file {}", to_backup.display());
            }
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
        Commands::Config { inst } => match inst {
            ConfigCommand::SetPath { path, moving } => {
                let old_path = config.backup_path()?.to_path_buf();
                let path = std::path::absolute(path)?;

                if *moving {
                    rustix::fs::renameat_with(CWD, &old_path, CWD, &path, RenameFlags::NOREPLACE)?;
                }

                if let Err(err) = config.set_backup_path_to(&path) {
                    if *moving {
                        rustix::fs::renameat_with(
                            CWD,
                            &path,
                            CWD,
                            &old_path,
                            RenameFlags::NOREPLACE,
                        )?;
                    }
                    return Err(err);
                }
            }
            ConfigCommand::ShowDir => {
                let path = backup.config.backup_path()?;
                println!("config path is: {}", path.display())
            }
            ConfigCommand::SetCompressionLevel { level } => {
                backup.config.set_compression_level(*level)?;
            }
        },
    }
    Ok(())
}
