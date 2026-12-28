#![allow(incomplete_features)]
#![feature(os_str_slice)]
#![feature(random)]

use std::ffi::OsString;
use std::fs;
use std::io::{stdin, stdout};
use std::path::{Path, PathBuf};

use clap::builder::{OsStringValueParser, TypedValueParser};
use clap::{Parser, Subcommand};
use rustix;
use rustix::fs::{CWD, RenameFlags};
use items::small_helpers::error::Result;

use crate::items::backuper::{backup_file, find_in_backup, restore_file};
use crate::items::small_helpers::error::SnapError;
use crate::items::small_helpers::name::{FileName, Natural};
use crate::items::small_helpers::tmp::validate_file_name;
use crate::items::small_helpers::config::{
    Config, Initialized, MAX_COMPRESSION_LEVEL, MIN_COMPRESSION_LEVEL,
};

mod io;
mod items;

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
        #[arg(value_parser = OsStringValueParser::new().try_map(|s| FileName::<Natural>::new(s)))]
        name: FileName,
    },
    Inspect {
        #[arg(value_parser = OsStringValueParser::new().try_map(|s| FileName::<Natural>::new(s)))]
        name: FileName,
    },
    List,
    Remove {
        #[arg(value_parser = OsStringValueParser::new().try_map(|s| FileName::<Natural>::new(s)))]
        name: FileName,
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
    //this clone is safe since this is a CI tool and u cant do 2 commands for the same run
    run(&commands, config.clone())
}

#[inline]
fn run(commands: &Commands, mut config: Config<Initialized>) -> Result<()> {
    match commands {
        Commands::New { to_backup } => {
            let to_backup = match to_backup {
                Some(path) => path,
                None => &std::env::current_dir()?,
            };

            let kind = fs::symlink_metadata(to_backup)?.file_type();
            if kind.is_dir() {
                todo!()
            } else if kind.is_file() {
                backup_file(to_backup, &config)?;
            } else if kind.is_symlink() {
                todo!()
            }
        }
        Commands::Restore { name } => {
            let path = find_in_backup(config.backup_dir()?, name, stdin().lock(), stdout())?;

            let kind = fs::symlink_metadata(path)?.file_type();

            if kind.is_dir() {
                todo!();
            } else if kind.is_file() {
                restore_file(&config, name)?;
            } else if kind.is_symlink() {
                todo!();
            }
        }
        _ => todo!(),
    }
    Ok(())
}
