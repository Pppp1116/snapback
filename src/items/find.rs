use std::fs::{self};
use std::io::{BufRead, Stdout, Write, stdout};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::read;

use zstd::zstd_safe::WriteBuf;

use crate::items::footer::Footer;
use crate::items::small_helpers::config::{Config, Initialized};
use crate::items::small_helpers::error::{Result, SnapError};
use crate::items::small_helpers::name::{FileName, Randomized};

///same as format macro but appends a new line
macro_rules! formatln {
    ($($args:tt)*) => {{
        let mut s = format!($($args)*);
        s.push('\n');
        s
        }
    };
}

pub(crate) fn find_in_backup(
    backup_path: &Path,
    name: &FileName,
    mut input: impl BufRead,
    mut output: impl Write,
) -> Result<PathBuf> {
    let mut found = Vec::new();

    let mut entries = fs::read_dir(backup_path)?.peekable();

    if entries.peek().is_none() {
        return Err(SnapError::EmptyDir);
    }

    for entry in entries {
        let entry = entry?;
        let entry_path = entry.path();

        let found_name = FileName::<Randomized>::try_from(entry_path.as_path())?;
        let found_name = found_name.remove_suffix()?;

        if *found_name == name.as_os_str() {
            found.push(entry_path);
        }
    }

    if found.is_empty() {
        return Err(SnapError::CoulntFind(name.clone()));
    } else if found.len() == 1 {
        return Ok(found.swap_remove(0));
    } else {
        let path = loop {
            output.write_all(formatln!("Multiple files with name {name} were found").as_bytes())?;
            output
                .write_all(formatln!("select the one that you wish to act uppon\n").as_bytes())?;

            let mut counter = 1;
            for path in &found {
                println!("{}", counter);
                if path.is_file() {
                    let footer = Footer::read(&path)?;

                    println!("{}", footer.metadata());
                } else if path.is_dir() {
                    //TODO: Show metadata

                    println!("dir {}", path.display());
                }

                counter += 1;
            }

            let mut user_input = String::new();

            input.read_line(&mut user_input)?;

            if user_input.is_empty() {
                println!("empty input\n");
                continue;
            }

            let num = match user_input.trim().parse::<usize>() {
                Ok(num) => num,
                Err(_) => continue,
            };

            if num > found.len() {
                println!("bigger number than the options");
                continue;
            }

            break found.swap_remove(num - 1);
        };
        return Ok(path);
    }
}
pub(crate) fn list(config: &Config<Initialized>, mut output: Stdout) -> Result<()> {
    let dir = config.backup_dir()?;

    let mut entries = fs::read_dir(dir)?.peekable();

    if entries.peek().is_none() {
        println!("Its empty");
    }

    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let file_type = fs::symlink_metadata(&path)?;
        let file_name = FileName::<Randomized>::try_from(path.as_path())?.remove_suffix()?;

        if file_type.is_dir() {
            output.write_all(&formatln!("Directory: {}", file_name).as_bytes())?;
        } else if file_type.is_file() {
            output.write_all(&formatln!("File: {}", file_name).as_bytes())?;
        } else if file_type.is_symlink() {
            output.write_all(&formatln!("Symlink: {}", file_name).as_bytes())?;
        }
    }
    Ok(())
}
