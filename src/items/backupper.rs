use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, stdin};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use blake3::Hash;
use encode_macro::Encode;

use crate::io::atomic_writer::{AtommicWriter, Finalize};
use crate::io::hash_reader::HashReader;
use crate::items::footer::{Footer, ItemMetadata};
use crate::items::symlink::Symlink;
use crate::small_helpers::config::{Config, Initialized};
use crate::small_helpers::decoding::Encode;
use crate::small_helpers::error::{Result, SnapError};
use crate::small_helpers::tmp::{Strip, validate_file_name};

#[derive(Encode)]
enum Entry {
    File(Hash),
    Folder,
    Symlink(Symlink),
}

struct Manifest {
    hashmap: HashMap<PathBuf, Entry>,
}
impl Manifest {
    const MANIFEST_NAME: &str = "manifest";
    pub(crate) fn new() -> Self {
        Self {
            hashmap: HashMap::new(),
        }
    }
    pub(crate) fn insert(&mut self, key: impl Into<PathBuf>, value: Entry) {
        self.hashmap.insert(key.into(), value);
    }
    pub(crate) fn get(&self, k: impl AsRef<Path>) -> Option<&Entry> {
        self.hashmap.get(k.as_ref())
    }

    //automaticly ads manifest name
    pub(crate) fn save(&self, dir: impl AsRef<Path>) -> Result<()> {
        let dir = dir.as_ref();

        let path = dir.join(Self::MANIFEST_NAME);

        let mut atom = AtommicWriter::new(path)?;

        self.hashmap.encode(&mut atom)?;

        atom.finalize()?;
        Ok(())
    }
    fn from(path: impl AsRef<Path>) -> Result<Self> {
        let mut file = File::open(path.as_ref().join(Self::MANIFEST_NAME))?;
        let hashmap = HashMap::<PathBuf, Entry>::decode(&mut file)?;

        Ok(Self { hashmap })
    }
}

pub(crate) struct Backup<'a> {
    pub(crate) config: &'a Config<Initialized>,
}

impl<'a> Backup<'a> {
    pub(crate) fn new(config: &'a Config<Initialized>) -> Result<Self> {
        Ok(Backup { config })
    }

    pub(crate) fn backup_file(&self, path: &Path) -> Result<()> {
        self.backup_file_to(path, self.config.backup_path()?)?;
        Ok(())
    }

    pub(crate) fn extract_metadata_from_dir(&self, path: impl AsRef<Path>) -> Result<ItemMetadata> {
        let path = path.as_ref();

        let path = ItemMetadata::append_metadata_if_needed(path);

        let metadata = ItemMetadata::read(path)?;

        Ok(metadata)
    }

    pub(crate) fn backup_symlink(&self, path: impl AsRef<Path>) -> Result<Symlink> {
        self.backup_symlink_to(path, self.config.backup_path()?)
    }

    fn backup_symlink_to(&self, src: impl AsRef<Path>, dst: impl AsRef<Path>) -> Result<Symlink> {
        let sym = Symlink::new(src.as_ref())?;
        sym.save(dst)?;
        Ok(sym)
    }

    fn backup_file_to(
        &self,
        path: impl AsRef<Path>,
        dst: impl AsRef<Path>,
    ) -> Result<blake3::Hash> {
        let result = || -> Result<Hash> {
            let path = path.as_ref();
            let dst = dst.as_ref();

            let footer = Footer::new(path, dst)?;
            let hash = footer.create(self.config.compression_level())?.hash();

            println!(
                "{} was saved",
                path.file_name()
                    .ok_or(SnapError::InvalidFileName)?
                    .display()
            );
            Ok(hash)
        };
        result()
    }
    fn backup_folder_to(
        &self,
        path: impl AsRef<Path>,
        dst_path: impl AsRef<Path>,
        manifest: Option<&mut Manifest>,
    ) -> Result<()> {
        let dst_path = dst_path.as_ref();
        let src = path.as_ref();
        let manifest = match manifest {
            Some(man) => man,
            None => &mut Manifest::new(),
        };

        //use a closure so if parcial backups occur cleanup the directory
        //TODO test recursion, revise everything and handle errors and parcial backups
        let mut result = || -> Result<()> {
            // metadata is inside closure so cleanup affects it if it errors
            let metadata = ItemMetadata::new(path.as_ref())?;
            metadata.save(dst_path)?;
            let mut stack: Vec<PathBuf> = vec![src.into()];

            while let Some(path) = stack.pop() {
                for entry in fs::read_dir(path)? {
                    let entry = entry?;
                    let file_path = entry.path();
                    let relative_path = file_path.strip_prefix(src)?;
                    let file_type = entry.file_type()?;

                    let dst = dst_path.join(relative_path);
                    // if is file process it to dst
                    // dst is the dst path + relative_path
                    if file_type.is_file() {
                        let hash = self.backup_file_to(&file_path, &dst)?;
                        manifest.insert(relative_path, Entry::File(hash));
                    }
                    // if is dir push to `stack`
                    else if file_type.is_dir() {
                        manifest.insert(relative_path, Entry::Folder);
                        fs::create_dir_all(&dst)?;
                        stack.push(file_path);
                    }
                    //if is symlink process  it to dst
                    //dst is dst_path + relative_path
                    else if file_type.is_symlink() {
                        let symlink = self.backup_symlink_to(&file_path, &dst)?;
                        manifest.insert(relative_path, Entry::Symlink(symlink));
                    }
                }
            }
            manifest.save(dst_path)?;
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
    /// this function attempts to update backup of a dir.
    /// It tries to not replace files when there are no changes for that it uses [`Entry`]
    ///
    /// In case it goes wrong it doesnt apply anything and it gets the directory to its original state.
    /// for that behavior it uses `hardlink`.
    /// In case everything goes well it atomicly replaces directorys
    pub(crate) fn update_folder(&self, src: impl AsRef<Path>) -> Result<()> {
        let src = src.as_ref();
        let name = src.file_name().ok_or(SnapError::InvalidFileName)?;

        let dst_path = self.find(name, stdin())?;

        let mut metadata = self.extract_metadata_from_dir(&dst_path)?;

        let result = || -> Result<()> {
            let mut manifest = Manifest::from(&dst_path)?;
            let mut stack = vec![src.to_owned()];

            while let Some(path) = stack.pop() {
                for item in fs::read_dir(path)? {
                    let item = item?;
                    let path = item.path();
                    let relative_path = path.strip_prefix(src)?;
                    let file_type = item.file_type()?;
                    let dst = dst_path.join(relative_path);

                    // returns entry if it exists
                    // WARNING:
                    //          we still need to check if versions have same content
                    let entry = match manifest.get(relative_path) {
                        Some(entry) => entry,
                        None => {
                            //if dir is missing we back it up normally
                            if file_type.is_dir() {
                                fs::create_dir_all(&dst)?;
                                manifest.insert(&relative_path, Entry::Folder);
                                stack.push(path);
                            }
                            // if file is missing backup normally  to dst
                            else if file_type.is_file() {
                                let hash = self.backup_file_to(&path, dst)?;
                                manifest.insert(&relative_path, Entry::File(hash));
                            }
                            // if symlink missing create new backup
                            else if file_type.is_symlink() {
                                let sym = self.backup_symlink_to(&path, &dst)?;
                                manifest.insert(&relative_path, Entry::Symlink(sym));
                            }
                            continue;
                        }
                    };
                    match &entry {
                        Entry::File(hash) => {
                            let current_hash = HashReader::new_from_path(&path)?.read_all()?;
                            //updsate file
                            if *hash != current_hash {
                                let hash = self.backup_file_to(&path, dst)?;
                                manifest.insert(relative_path, Entry::File(hash));
                            }
                        }
                        Entry::Folder => {
                            if !dst.exists() {
                                fs::create_dir(&dst)?;
                                manifest.insert(relative_path, Entry::Folder);
                            }
                            stack.push(path);
                        }
                        Entry::Symlink(before) => {
                            //backup symlinkk
                            let symlink_current = Symlink::new(&path)?;

                            //if the current backed up symlink differs from the current overwrite it
                            if symlink_current != *before {
                                symlink_current.save(&dst)?;
                                manifest.insert(relative_path, Entry::Symlink(symlink_current));
                            }
                        }
                    }
                }
            }
            manifest.save(&dst_path)?;
            metadata.update_time()?;
            metadata.save(dst_path)?;
            Ok(())
        };
        if let Err(err) = result() {
            //TODO: how handle error
            return Err(err);
        }
        Ok(())
    }

    #[inline]
    fn cleanup(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();

        if path.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
        Ok(())
    }

    pub(crate) fn backup_folder(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();

        let folder_name = path.file_name().ok_or(SnapError::Custom("invalid name"))?;
        let folder_dst = self.config.backup_path()?.join(folder_name);
        fs::create_dir(&folder_dst)?;

        self.backup_folder_to(path, &folder_dst, None)
    }

    pub(crate) fn restore_file(&self, name: impl AsRef<OsStr>) -> Result<()> {
        let name = name.as_ref();
        validate_file_name(name)?;

        let path = self.find(name, stdin())?;
        let mut file = File::open(path)?;

        Footer::restore(&mut file)?;

        Ok(())
    }

    pub(crate) fn inspect(&self, name: impl AsRef<OsStr>) -> Result<()> {
        let path = self.find(name, stdin())?;

        if path.is_file() {
            let mut file = File::open(path)?;

            let (footer, _) = Footer::read_footer(&mut file)?;

            println!("{}", footer.metadata());
        } else if path.is_dir() {
            let metadata = self.extract_metadata_from_dir(&path)?;
            println!("{}", metadata);
        } else if path.is_symlink() {
            let symlink = Symlink::read(&path)?;
            let link = symlink.link();

            println!("symlink with link: {}", link.display());
        }

        Ok(())
    }

    //TODO: this is a tmp fix it doesnt handle recursion betwen dirs + is duplicate
    pub(crate) fn list(&self) -> Result<()> {
        for file in fs::read_dir(self.config.backup_path()?)? {
            let file = file?;

            let ftype = match file.file_type() {
                Ok(i) => i,
                Err(_) => {
                    let name = file.file_name();
                    eprint!("couldnt get file type of {}", name.display());
                    continue;
                }
            };

            let file_name = file.file_name();
            let name = if ftype.is_file() {
                file_name.strip_prefix()
            } else {
                file_name.as_os_str()
            };
            if ftype.is_dir() {
                println!("dir: {}", name.display());
            } else if ftype.is_symlink() {
                println!("symlink: {}", name.display());
            } else if ftype.is_file() {
                println!("file: {}", name.display())
            }
        }
        Ok(())
    }
    pub(crate) fn delete(&self, name: impl AsRef<OsStr>, input: impl Read) -> Result<()> {
        let path = self.find(name, input)?;

        if path.symlink_metadata()?.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }

        Ok(())
    }
    fn find(&self, name: impl AsRef<OsStr>, input: impl Read) -> Result<PathBuf> {
        let mut input = BufReader::new(input);
        let name = name.as_ref();

        let mut found_list = Vec::new();
        for file in fs::read_dir(self.config.backup_path()?)? {
            let file = file?;

            let fname = file.file_name();

            if fname.as_bytes().starts_with(name.as_bytes()) {
                found_list.push(file.path());
            }
        }
        if found_list.is_empty() {
            Err(SnapError::NoFilesNamed(name.into()))
        } else if found_list.len() == 1 {
            Ok(found_list.swap_remove(0))
        } else {
            let choosen = loop {
                println!("\nMultiple files with name {} were found", name.display());
                println!("\nPlease insert the number associated with the file you want");

                for (i, path) in found_list.iter().enumerate() {
                    println!();
                    let file_name = path
                        .file_name()
                        .ok_or(SnapError::Custom("filename error"))?;
                    let file_type = path.symlink_metadata()?.file_type();
                    let file_name = file_name.display();
                    let metadata = if file_type.is_file() {
                        println!("{i}) file: {file_name}");
                        File::open(path)
                            .map_err(SnapError::from)
                            .and_then(|mut file| Footer::read_footer(&mut file))
                            .map(|(footer, _)| println!("{}", footer.metadata()))
                    } else if file_type.is_dir() {
                        println!("{i}) dir: {file_name}");
                        self.extract_metadata_from_dir(path)
                            .map(|metadata| println!("{metadata}"))
                    } else {
                        let kind = if file_type.is_symlink() {
                            "symlink"
                        } else {
                            "entry"
                        };
                        println!("{i}) {kind}: {file_name}");
                        continue;
                    };

                    if let Err(error) = metadata {
                        println!("Backup metadata unavailable ({error})");
                    }
                }

                let mut line = String::new();
                let read = input.read_line(&mut line)?;
                if read == 0 {
                    return Err(SnapError::Custom("EOF"));
                }
                let Ok(selection) = line.trim().parse::<usize>() else {
                    println!("please insert valid number");
                    continue;
                };

                if selection < found_list.len() {
                    break found_list.swap_remove(selection);
                }
            };
            Ok(choosen)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::io::Write;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn test_find() {
        let tmpdir = tempdir().unwrap();

        bolero::check!()
            .with_type::<Vec<u8>>()
            .cloned()
            .for_each(|bytes| {
                let config = Config::new_testing(tmpdir.path(), 3);
                let backup = Backup::new(&config).unwrap();
                let name = OsStr::from_bytes(&bytes);
                match validate_file_name(name) {
                    Ok(_) => (),
                    Err(_) => return,
                };
                let file_path = tmpdir.path().join(name);
                File::create(&file_path).unwrap();

                let path = backup.find(name, &b""[..]).unwrap();

                assert_eq!(path, file_path);
                fs::remove_file(path).unwrap();
            })
    }

    #[test]
    fn remove_with_legacy_folder_and_matching_archive() {
        let dir = tempdir().unwrap();
        let store = dir.path().join("snapback");
        let legacy_folder = store.join("snapback");
        fs::create_dir_all(&legacy_folder).unwrap();
        let config = Config::new_testing(&store, 3);
        let backup = Backup::new(&config).unwrap();
        let source_file = dir.path().join("source");
        fs::write(&source_file, b"example data").unwrap();
        backup.backup_file(&source_file).unwrap();

        backup.delete("snapback", &b"1\n"[..]).unwrap();
        assert_eq!(fs::read_dir(&store).unwrap().count(), 1);
        assert!(source_file.exists());
    }

    #[test]
    fn backup_file_uses_configured_compression_level() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("source");
        let data = b"example data for compression testing\n".repeat(1024);
        fs::write(&src, &data).unwrap();

        for (level, expected_level) in [(-5, -5), (10, 10), (i32::MIN, -131072), (i32::MAX, 22)] {
            let dst = dir.path().join(level.to_string());
            let config = Config::new_testing(&dst, level);
            let backup = Backup::new(&config).unwrap();
            backup.backup_file(&src).unwrap();

            let archive = fs::read_dir(&dst).unwrap().next().unwrap().unwrap();
            let mut file = File::open(archive.path()).unwrap();
            let (footer, offset) = Footer::read_footer(&mut file).unwrap();
            let mut compressed = Vec::new();
            file.take(offset).read_to_end(&mut compressed).unwrap();

            let mut encoder =
                zstd::stream::write::Encoder::new(Vec::new(), expected_level).unwrap();
            encoder.write_all(&data).unwrap();
            assert_eq!(
                compressed,
                encoder.finish().unwrap(),
                "compression level {level}"
            );
            assert_eq!(
                zstd::stream::decode_all(compressed.as_slice()).unwrap(),
                data
            );
            assert_eq!(footer.hash(), blake3::hash(&data));
        }
    }

    #[test]
    fn backup_failure_cleanup() {
        let report = faine::Runner::default()
            .run(|_| {
                let dir = tempfile::tempdir().unwrap();

                let src = dir.path().join("source.txt");
                let dst = dir.path().join("backup.snap");

                fs::write(&src, b"example data").unwrap();

                let config = &Config::new_testing(&dst, 3);
                let backup = Backup::new(config).unwrap();
                let result = backup.backup_file(&src);

                let archives: Vec<_> = fs::read_dir(&dst)
                    .unwrap()
                    .map(|entry| entry.unwrap().path())
                    .collect();
                match result {
                    Ok(_) => {
                        assert_eq!(archives.len(), 1);
                        let file = File::open(&archives[0]).unwrap();
                        let mut decoder = zstd::stream::read::Decoder::new(file)
                            .unwrap()
                            .single_frame();
                        let mut contents = Vec::new();
                        decoder.read_to_end(&mut contents).unwrap();
                        assert_eq!(contents, b"example data");
                    }
                    Err(_) => {
                        assert!(archives.is_empty());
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
            .for_each(|contents_1| {
                let dir = tempfile::tempdir().unwrap();

                let src = dir.path().join("source");
                fs::create_dir_all(&src).unwrap();
                let dst = dir.path().join("backup.snap");

                let config = &Config::new_testing(&dst, 3);
                let backup = Backup::new(config).unwrap();
                let list = vec!["banan", "nfdk"];

                for file_name in &list {
                    let path = src.clone().join(file_name);
                    fs::write(path, &contents_1).unwrap();
                }
                backup.backup_folder_to(&src, &dst, None).unwrap();

                for name in &list {
                    assert!(dst.join(name).exists())
                }
            });
    }
    #[test]
    fn backup_nested_dir() {
        let tmp = tempfile::tempdir().unwrap();

        let src = tmp.path().join("src");
        let dst = tmp.path().join("dst");

        let files = ["a.txt", "dir/b.txt", "dir/nested/c.txt", "other/d.txt"];

        let paths: Vec<PathBuf> = files.iter().map(|file| src.join(file)).collect();

        for path in &paths {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"Hello world").unwrap();
        }

        let config = Config::new_testing(&dst, 3);
        let backup = Backup::new(&config).unwrap();

        backup.backup_folder(&src).unwrap();

        let mut backups = vec![];
        for file in fs::read_dir(&dst).unwrap() {
            let file = file.unwrap();

            backups.push(file.path())
        }

        let dst_paths: Vec<PathBuf> = files.iter().map(|name| dst.join(name)).collect();

        let dst_paths = dst_paths
            .iter()
            .map(|path| path.strip_prefix(&dst).unwrap())
            .collect::<HashSet<_>>();
        let src_paths = paths
            .iter()
            .map(|path| path.strip_prefix(&src).unwrap())
            .collect::<HashSet<_>>();

        assert_eq!(src_paths, dst_paths)
    }
    #[test]
    fn backup_dir_failure_cleanup() {
        let report = faine::Runner::default()
            .run(|_| {
                let dir = tempfile::tempdir().unwrap();

                let src = dir.path().join("source");
                let dst = dir.path().join("backup.snap");

                fs::create_dir_all(&src).unwrap();

                let config = Config::new_testing(&dst, 3);
                let backup = Backup::new(&config).unwrap();

                let list = ["banan", "nfdk"];
                let contents = b"example data";

                for name in list {
                    fs::write(src.join(name), contents).unwrap();
                }

                match backup.backup_folder_to(&src, &dst, None) {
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
    #[test]
    fn backup_dir_update() {
        let backup_dir = tempdir().unwrap();
        let dir = tempdir().unwrap();
        let src = dir.path();
        let dst = backup_dir.path().join(src.file_name().unwrap());

        let files = ["potato", "is/read dead", "ends/hippos"];
        let original = b"original contents";
        for name in files {
            let path = src.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, original).unwrap();
        }

        let config = Config::new_testing(backup_dir.path(), 3);
        let backup = Backup::new(&config).unwrap();
        backup.backup_folder(src).unwrap();

        let unchanged_dir = dst.join("ends/hippos");
        let archives: Vec<_> = fs::read_dir(&unchanged_dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(archives.len(), 1);
        let unchanged_archive = &archives[0];
        let unchanged_contents = fs::read(unchanged_archive).unwrap();

        let changes = [
            ("potato", b"updated root file".as_slice()),
            ("is/read dead", b"updated nested file".as_slice()),
        ];
        for (name, contents) in changes {
            fs::write(src.join(name), contents).unwrap();
        }

        backup.update_folder(src).unwrap();

        let manifest = Manifest::from(&dst).unwrap();
        for (name, contents) in changes {
            assert!(
                matches!(
                    manifest.get(name),
                    Some(Entry::File(hash)) if *hash == blake3::hash(contents)
                ),
                "manifest has an incorrect hash for {name}"
            );

            let found = fs::read_dir(dst.join(name)).unwrap().any(|entry| {
                let mut file = File::open(entry.unwrap().path()).unwrap();
                let (_, offset) = Footer::read_footer(&mut file).unwrap();
                zstd::stream::decode_all(file.take(offset)).unwrap() == contents
            });
            assert!(found, "updated contents missing from backup for {name}");
        }

        assert!(matches!(
            manifest.get("ends/hippos"),
            Some(Entry::File(hash)) if *hash == blake3::hash(original)
        ));
        assert_eq!(fs::read_dir(&unchanged_dir).unwrap().count(), 1);
        assert_eq!(fs::read(unchanged_archive).unwrap(), unchanged_contents);
    }
}
