use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::items::footer::Footer;
use crate::small_helpers::config::{Config, Initialized};
use crate::small_helpers::error::{Result, SnapEror};
use crate::small_helpers::tmp::is_valid_file_name;

pub(crate) struct Backup {
    config: Config<Initialized>,
}

impl Backup {
    pub(crate) fn new(config: Config<Initialized>) -> Result<Self> {
        Ok(Backup { config })
    }

    pub(crate) fn backup_file(&self, path: &Path) -> Result<()> {
        let footer = Footer::new(path, self.config.path())?;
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
        is_valid_file_name(&name)?;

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

    fn find(&self, name: impl AsRef<str>) -> Result<PathBuf> {
        let name = name.as_ref();
        let target_name = name;

        let mut found_list = Vec::new();
        for file in fs::read_dir(&self.config.path())? {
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
