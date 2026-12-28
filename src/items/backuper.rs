use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write, stdin, stdout};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::items::footer::{Footer, Hashed, ItemMetadata};
use crate::items::small_helpers::config::{self, Config, Initialized};
use crate::items::small_helpers::error::{Result, SnapError};
use crate::items::small_helpers::name::{FileName, Natural};
use crate::items::small_helpers::tmp::{Strip, validate_file_name};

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

    for entry in fs::read_dir(backup_path)? {
        let entry = entry?;
        let entry_path = entry.path();

        let found_name = FileName::<Natural>::try_from(entry_path.as_path())?;

        if found_name.as_os_str().strip_prefix() == name.as_os_str() {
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

pub(crate) fn backup_file(file_path: &Path, config: &Config<Initialized>) -> Result<()> {
    let backup_dir = config.backup_dir()?;
    let level = config.compression_level();

    //get the natural file name from path, and randomize it
    let file_name = FileName::<Natural>::try_from(file_path)?.randomize();

    //create footer
    let footer = Footer::new(file_path)?;

    //save footer
    footer.create(level, &backup_dir.join(file_name))?;

    Ok(())
}

pub(crate) fn restore_file(config: &Config<Initialized>, name: &FileName) -> Result<()> {
    let dir = config.backup_dir()?;

    //find the file
    let path = find_in_backup(dir, name, stdin().lock(), stdout())?;

    let file_type = fs::symlink_metadata(&path)?.file_type();
    //error if not file
    if !file_type.is_file() {
        return Err(SnapError::ExpectedFile(path.into()));
    }

    let mut file = File::open(path)?;

    //restore footer
    let footer = Footer::restore(&mut file)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::small_helpers::test::FileSystem;

    #[test]
    fn round_trip() {
        bolero::check!()
            .with_type::<Vec<u8>>()
            .for_each(|data| -> Result<()> {
                let filesystem = FileSystem::new()?;
                let config = Config::new_testing(&filesystem.backup, 3);
                let file_name = FileName::new("banana")?;
                let path = filesystem.src.join(&file_name);

                fs::write(&path, data)?;
                backup_file(&path, &config)?;

                fs::remove_file(&path)?;
                restore_file(&config, &file_name)?;

                assert_eq!(fs::read(&path)?, *data);

                Ok(())
            });
    }
}
