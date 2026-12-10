use std::fs::{self, File, FileType};
use std::io::{self, BufRead, BufReader, Read, stdin};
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
        self.backup_file_to(path, self.path)
    }

    fn backup_file_to(&self, path: impl AsRef<Path>, dst: impl AsRef<Path>) -> Result<()> {
        let resullt = || -> Result<()> {
            let path = path.as_ref();
            let dst = dst.as_ref();

            let footer = Footer::new(path, dst)?;
            footer.create()?;

            println!(
                "{} was saved",
                path.file_name()
                    .ok_or(SnapEror::Custom("no name".into()))?
                    .display()
            );
            Ok(())
        };

        match resullt() {
            Ok(_) => Ok(()),
            Err(e) => {
                eprintln!("failiure in critical path, aborting");
                self.cleanup(dst)?;
                Err(e)
            }
        }
    }
    fn backup_folder_to(&self, path: impl AsRef<Path>, dst_path: impl AsRef<Path>) -> Result<()> {
        let dst_path = dst_path.as_ref();
        let dir = fs::read_dir(path)?;

        //use a closure so if parcial backups occur cleanup the directory
        //TODO test recursion, revise everything and handle errors and parcial backups
        let result = || -> Result<()> {
            for file in dir {
                let file = file?;
                let file_metadata = file.metadata()?;
                let file_type = file_metadata.file_type();
                let file_path = file.path();
                let file_name = file.file_name();

                if file_type.is_dir() {
                    self.backup_folder_to(&file_path, &dst_path.join(&file_name))?;
                } else if file_type.is_file() {
                    self.backup_file_to(&file_path, &dst_path.join(&file_name))?;
                } else if file_type.is_symlink() {
                    let target = std::fs::read_link(file_path)?;
                    std::os::unix::fs::symlink(target, dst_path.join(file_name))?;
                } else {
                    eprintln!(
                        "skiping backup for file type {:?} named {} because its type its not recognized",
                        file_type,
                        file_name.display()
                    )
                }
            }
            Ok(())
        };

        match result() {
            Ok(_) => Ok(()),
            Err(e) => {
                eprintln!("critical error encountered, aborting");
                self.cleanup(dst_path)?;
                Err(e)
            }
        }
    }

    #[inline]
    fn cleanup(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if path.starts_with(self.path) {
            fs::remove_dir_all(path)?;
        }
        Ok(())
    }

    pub(crate) fn backup_folder(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();

        let folder_name = path
            .file_name()
            .ok_or(SnapEror::Custom("invalid name".to_string()))?;
        let folder_dst = self.path.join(folder_name);
        fs::create_dir_all(&folder_dst)?;

        self.backup_folder_to(path, &folder_dst)
    }
    fn update_dir_to(&self, name: impl AsRef<str>, path: impl AsRef<Path>) -> Result<()> {
        let found = self.find(&name, stdin())?;
        let path = path.as_ref();

        let update = || -> Result<()> {
            for item in fs::read_dir(found)? {
                let item = item?;
                let metadata = item.metadata()?;
                let ftype = metadata.file_type();
                let item_path = item.path();

                if ftype.is_file() {
                    self.backup_file(&name)?;
                } else if ftype.is_dir() {
                    self.update_dir_to(&name, item_path.join(item.file_name()))?;
                } else if ftype.is_symlink() {
                    Symlink::
                }
            }
            Ok(())
        };
        match update() {
            Ok(e) => Ok(e),
            Err(e) => {
                self.cleanup(path)?;
                Err(e)
            }
        }
        Ok(())
    }

    pub(crate) fn restore_file(&self, name: impl AsRef<str>) -> Result<()> {
        let name = name.as_ref();
        validate_file_name(&name)?;

        let path = self.find(&name, stdin())?;
        let mut file = File::open(path)?;

        Footer::restore(&mut file)?;

        Ok(())
    }

    pub(crate) fn inspect(&self, name: impl AsRef<str>) -> Result<()> {
        let path = self.find(name, stdin())?;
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
    fn find(&self, name: impl AsRef<str>, input: impl Read) -> Result<PathBuf> {
        let mut input = BufReader::new(input);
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

                let mut line = String::new();
                let read = input.read_line(&mut line)?;
                if read == 0 {
                    return Err(SnapEror::Custom("EOF".to_string()));
                }
                let Ok(selection) = line.trim().parse::<usize>() else {
                    println!("please insert valid number");
                    continue;
                };

                if selection < found_list.len() {
                    break found_list.swap_remove(selection);
                }
            };
            return Ok(choosen);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::stdin;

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

                let path = backup.find(name, io::stdin()).unwrap();

                assert_eq!(path, file_path);
                fs::remove_file(path).unwrap();
            })
    }
    #[test]
    fn backup_failure_cleanup() {
        let report = faine::Runner::default()
            .run(|_| {
                let dir = tempfile::tempdir().unwrap();

                let src = dir.path().join("source.txt");
                let dst = dir.path().join("backup.snap");

                fs::write(&src, b"example data").unwrap();

                let config = &Config::new_testing(&dst);
                let backup = Backup::new(config).unwrap();
                let result = backup.backup_file(&dst);

                match result {
                    Ok(_) => {
                        assert!(dst.exists());
                    }
                    Err(_) => {
                        assert!(!dst.exists());
                    }
                }

                assert_eq!(fs::read(&src).unwrap(), b"example data");
            })
            .unwrap();

        println!("{:#?}", report.traces);
    }
    #[test]
    fn backup_dir() {
        bolero::check!()
            .with_type::<Vec<u8>>()
            .cloned()
            .for_each(|(contents_1)| {
                let dir = tempfile::tempdir().unwrap();

                let src = dir.path().join("source");
                fs::create_dir_all(&src).unwrap();
                let dst = dir.path().join("backup.snap");

                let config = &Config::new_testing(&dst);
                let backup = Backup::new(config).unwrap();
                let list = vec!["banan", "nfdk"];

                for file_name in &list {
                    let path = src.clone().join(file_name);
                    fs::write(path, &contents_1).unwrap();
                }
                backup.backup_folder_to(&src, &dst).unwrap();

                for name in &list {
                    assert!(dst.join(name).exists())
                }
            });
    }
    #[test]
    fn backup_dir_failure_cleanup() {
        let report = faine::Runner::default()
            .run(|_| {
                let dir = tempfile::tempdir().unwrap();

                let src = dir.path().join("source");
                let dst = dir.path().join("backup.snap");

                fs::create_dir_all(&src).unwrap();

                let config = Config::new_testing(&dst);
                let backup = Backup::new(&config).unwrap();

                let list = ["banan", "nfdk"];
                let contents = b"example data";

                for name in list {
                    fs::write(src.join(name), contents).unwrap();
                }

                match backup.backup_folder_to(&src, &dst) {
                    Ok(_) => {
                        for name in list {
                            assert!(dst.join(name).exists());
                        }
                    }
                    Err(_) => {
                        assert!(!dst.exists());
                    }
                }

                //check that the original files are good
                for name in list {
                    assert_eq!(fs::read(src.join(name)).unwrap(), contents);
                }
            })
            .unwrap();

        println!("{:#?}", report.traces);
    }
}
