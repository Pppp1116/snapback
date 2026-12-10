use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, stdin};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::items::footer::{Footer, Hashed};
use crate::items::metadata::{Entry, MANIFEST_NAME, Manifest};
use crate::items::symlink::Symlink;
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
        self.backup_file_to(path, self.path).map(|_| ())
    }

    fn backup_file_to(
        &self,
        path: impl AsRef<Path>,
        dst: impl AsRef<Path>,
    ) -> Result<Footer<Hashed>> {
        let path = path.as_ref();
        let footer = Footer::new(path, dst.as_ref())?.create()?;
        println!("{} was saved", path.display());
        Ok(footer)
    }

    fn backup_folder_to(&self, path: impl AsRef<Path>, dst_path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let dst_path = dst_path.as_ref();
        match fs::symlink_metadata(path.join(MANIFEST_NAME)) {
            Ok(_) => return Err(SnapEror::InvalidFileName(MANIFEST_NAME.into())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let created = match fs::create_dir(dst_path) {
            Ok(()) => true,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if !fs::symlink_metadata(dst_path)?.is_dir() {
                    return Err(error.into());
                }
                false
            }
            Err(error) => return Err(error.into()),
        };

        let result = (|| {
            let mut manifest = Manifest::default();
            self.backup_folder_entries(path, path, dst_path, &mut manifest)?;
            manifest.save(dst_path)
        })();

        if result.is_err() && created {
            self.cleanup(dst_path)?;
        }
        result
    }

    fn backup_folder_entries(
        &self,
        root: &Path,
        src_path: &Path,
        dst_path: &Path,
        manifest: &mut Manifest,
    ) -> Result<()> {
        for item in fs::read_dir(src_path)? {
            let item = item?;
            let file_type = item.file_type()?;
            let file_path = item.path();
            let relative_path = file_path.strip_prefix(root)?.to_path_buf();
            let file_name = item.file_name();

            let entry = if file_type.is_dir() {
                let child_dst = dst_path.join(&file_name);
                match fs::create_dir(&child_dst) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                        if !fs::symlink_metadata(&child_dst)?.is_dir() {
                            return Err(error.into());
                        }
                    }
                    Err(error) => return Err(error.into()),
                }
                self.backup_folder_entries(root, &file_path, &child_dst, manifest)?;
                Entry::Folder
            } else if file_type.is_file() {
                Entry::File(
                    self.backup_file_to(&file_path, &dst_path.join(&file_name))?
                        .hash(),
                )
            } else if file_type.is_symlink() {
                self.backup_symlink_to(&file_path, &dst_path.join(&file_name))?
            } else {
                eprintln!("Skipping unsupported file type at {}", file_path.display());
                continue;
            };
            manifest.insert(relative_path, entry);
        }
        Ok(())
    }

    fn backup_symlink_to(&self, path: &Path, dst: &Path) -> Result<Entry> {
        let symlink = Symlink::new(path)?;
        match std::os::unix::fs::symlink(symlink.link(), dst) {
            Ok(()) => {}
            Err(error)
                if error.kind() == io::ErrorKind::AlreadyExists
                    && fs::read_link(dst).is_ok_and(|target| target == symlink.link()) => {}
            Err(error) => return Err(error.into()),
        }
        Ok(Entry::Symlink(symlink.link().to_path_buf()))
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
        let destination_root = fs::canonicalize(self.path)?;
        if destination_root
            .join(folder_name)
            .starts_with(fs::canonicalize(path)?)
        {
            return Err(SnapEror::Custom(
                "backup destination is inside the source folder".into(),
            ));
        }
        self.backup_folder_to(path, &folder_dst)
    }
    /* Recovered update_dir_to draft from Neovim undo history.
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
    */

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
                let result = backup.backup_file(&src);

                assert_eq!(
                    fs::read_dir(&dst).unwrap().count(),
                    usize::from(result.is_ok())
                );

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
    fn folder_manifest_records_nested_files_and_dangling_links() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("source");
        let nested = src.join("nested");
        fs::create_dir_all(&nested).unwrap();
        let file = nested.join("file");
        fs::write(&file, b"example data").unwrap();
        std::os::unix::fs::symlink("missing", src.join("link")).unwrap();

        let dst = dir.path().join("backups");
        let config = Config::new_testing(&dst);
        let backup = Backup::new(&config).unwrap();
        backup.backup_folder(&src).unwrap();

        let archive = dst.join("source");
        let manifest = Manifest::extract(&archive).unwrap();
        let hash = crate::io::hash_reader::HashReader::new_from_path(&file)
            .unwrap()
            .read_all()
            .unwrap();
        assert_eq!(manifest.get(Path::new("nested")), Some(&Entry::Folder));
        assert_eq!(
            manifest.get(Path::new("nested/file")),
            Some(&Entry::File(hash))
        );
        assert_eq!(
            manifest.get(Path::new("link")),
            Some(&Entry::Symlink(PathBuf::from("missing")))
        );
        assert_eq!(
            fs::read_link(archive.join("link")).unwrap(),
            Path::new("missing")
        );
    }
    #[test]
    fn backup_dir_failure_cleanup() {
        let report = faine::Runner::default()
            .run(|_| {
                let dir = tempfile::tempdir().unwrap();

                let src = dir.path().join("source");
                let root = dir.path().join("backups");
                let dst = root.join("source");

                fs::create_dir_all(&src).unwrap();

                let config = Config::new_testing(&root);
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
