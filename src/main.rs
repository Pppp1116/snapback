#![allow(incomplete_features)]
#![feature(random)]

use std::fs;
use std::io::{stdin, stdout};
use std::path::PathBuf;

use clap::builder::{OsStringValueParser, TypedValueParser};
use clap::{Parser, Subcommand};
use items::small_helpers::error::Result;

use crate::items::backuper::{backup_file, backup_symlink, read_file_footer, read_symlink};
use crate::items::find::{find_in_backup, list};
use crate::items::folder_backuper::{backup_folder, extract_folder_metadata};
use crate::items::restore::{restore_file, restore_symlink};
use crate::items::small_helpers::config::{
    Config, Initialized, MAX_COMPRESSION_LEVEL, MIN_COMPRESSION_LEVEL,
};
use crate::items::small_helpers::error::SnapError;
use crate::items::small_helpers::name::{FileName, Natural};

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
        #[arg(value_parser = OsStringValueParser::new().try_map(|s| FileName::<Natural>::new(s)))]
        name: FileName,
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
                Some(path) => {
                    if path == "." {
                        &std::env::current_dir()?
                    } else {
                        path
                    }
                }
                None => &std::env::current_dir()?,
            };
            if !to_backup.exists() {
                println!(
                    "No item in {}, in {}",
                    to_backup
                        .file_name()
                        .ok_or(SnapError::InvalidFileName)?
                        .display(),
                    to_backup.parent().ok_or(SnapError::EmptyPath)?.display()
                );
            }

            let kind = fs::symlink_metadata(to_backup)?.file_type();
            if kind.is_dir() {
                backup_folder(to_backup, &config)?;
            } else if kind.is_file() {
                backup_file(to_backup, &config)?;
            } else if kind.is_symlink() {
                backup_symlink(&config, &to_backup)?;
            }
            println!("{} backed up successfully", to_backup.display());
        }
        Commands::Restore { name } => {
            let path = find_in_backup(config.backup_dir()?, name, stdin().lock(), stdout())?;

            let kind = fs::symlink_metadata(path)?.file_type();

            if kind.is_dir() {
                todo!();
            } else if kind.is_file() {
                restore_file(&config, &name)?;
            } else if kind.is_symlink() {
                restore_symlink(&config, &name)?;
            }
            println!("{}, saved successfully", name);
        }
        Commands::Config { inst } => match inst {
            ConfigCommand::ShowDir => println!("{}", config.backup_dir()?.display()),
            ConfigCommand::SetCompressionLevel { level } => config.set_compression_level(*level)?,
            ConfigCommand::SetPath { path, moving } => {
                if *moving {
                    std::process::Command::new("cp")
                        .arg("-r")
                        .arg(config.backup_dir()?.join("."))
                        .arg(path)
                        .status()?;
                }
                config.set_backup_path_to(&path)?;
            }
        },
        Commands::List => {
            list(&config, stdout())?;
        }
        Commands::Inspect { name } => {
            let path = find_in_backup(config.backup_dir()?, name, stdin().lock(), stdout())?;
            let file_type = fs::symlink_metadata(&path)?;

            if file_type.is_dir() {
                let metadata = extract_folder_metadata(&path)?;
                println!("{}", metadata)
            } else if file_type.is_file() {
                let footer = read_file_footer(&path)?;
                println!("{}", footer.metadata())
            } else if file_type.is_symlink() {
                let symlink = read_symlink(&path)?;
                println!("symlink link: {}\n", symlink.link().display());
            }
        }
        Commands::Remove { name } => {
            let path = find_in_backup(config.backup_dir()?, name, stdin().lock(), stdout())?;
            let file_type = fs::symlink_metadata(&path)?;

            if file_type.is_dir() {
                fs::remove_dir_all(&path)?;
            } else {
                fs::remove_file(&path)?;
            }
            println!("{} removed successfully", name.display());
        }

        _ => todo!("not implemented"),
    }
    Ok(())
}
