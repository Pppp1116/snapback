use std::fs::{self, File, FileType};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::items::footer::Footer;
use crate::small_helpers::config::{Config, Initialized};
use crate::small_helpers::error::{Result, SnapEror};
use crate::small_helpers::tmp::validate_file_name;

pub(crate) struct Backup<'a> {
    path: &'a Path,
}

impl<'a> Backup<'a> {
    pub(crate) fn new(config: &'a Config<Initialized>) -> Result<Self> {
        Ok(Backup {
            path: config.backup_path()?,
        })
    }

    pub(crate) fn backup_file(&self, path: &Path) -> Result<()> {
        let footer = Footer::new(path, self.path)?;
        footer.create()?;

        println!(
            "{} was saved",
            path.file_name()
                .ok_or(SnapEror::Custom("no name".into()))?
                .display()
        );

        Ok(())
    }
    pub(crate) fn restore_file(&self, name: impl AsRef<str>) -> Result<()> {
        let name = name.as_ref();
        validate_file_name(&name)?;

        let path = self.find(&name)?;
        let mut file = File::open(path)?;

        Footer::restore(&mut file)?;

        Ok(())
    }

    pub(crate) fn inspect(&self, name: impl AsRef<str>) -> Result<()> {
        let path = self.find(name)?;
        let mut file = File::open(path)?;

        let (footer, _) = Footer::read_footer(&mut file)?;

        println!("{}", footer.metadata());
        Ok(())
    }

    //TODO: this is a tmp fix it doesnt handle recursion betwen dirs + is duplicate
    pub(crate) fn list(&self) -> Result<()> {
        for file in fs::read_dir(&self.path)? {
            let file = file?;

            let ftype = match file.file_type() {
                Ok(i) => i,
                Err(_) => {
                    let name = file.file_name();
                    eprint!("couldnt get file type of {}", name.display());
                    continue;
                }
            };

            if !ftype.is_file() {
                continue;
            }

            let name = file.file_name();
            println!("{}", name.display());
        }
        Ok(())
    }
    fn find(&self, name: impl AsRef<str>) -> Result<PathBuf> {
        let name = name.as_ref();

        let mut found_list = Vec::new();
        for file in fs::read_dir(self.path)? {
            let file = file?;

            let fname = file.file_name();

            if fname.as_bytes().starts_with(name.as_bytes()) {
                found_list.push(file.path());
            }
        }
        if found_list.is_empty() {
            return Err(SnapEror::NoFilesNamed(name.to_string()));
        } else if found_list.len() == 1 {
            return Ok(found_list.swap_remove(0));
        } else {
            let choosen = loop {
                println!("Multiple files with name {name} were found");
                println!("Please insert the number associated with the file you want");

                for (i, path) in found_list.iter().enumerate() {
                    let mut file = File::open(path)?;
                    let (footer, _) = Footer::read_footer(&mut file)?;
                    println!("{i})");
                    println!("{}", footer.metadata());
                }

                let mut input = String::new();
                io::stdin().read_line(&mut input)?;
                let Ok(selection) = input.trim().parse::<usize>() else {
                    println!("please insert valid number");
                    continue;
                };

                if selection < found_list.len() {
                    break found_list.swap_remove(0);
                }
            };
            return Ok(choosen);
        }
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn test_find() {
        let tmpdir = tempdir().unwrap();
        let backup = Backup {
            path: tmpdir.path(),
        };

        bolero::check!()
            .with_type::<String>()
            .cloned()
            .for_each(|name| {
                match validate_file_name(&name) {
                    Ok(_) => (),
                    Err(_) => return,
                };
                let file_path = tmpdir.path().join(&name);
                File::create(&file_path).unwrap();

                let path = backup.find(name).unwrap();

                assert_eq!(path, file_path);
                fs::remove_file(path).unwrap();
            })
    }
}
