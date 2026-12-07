// SPDX-License-Identifier: GPL-3.0-only
use super::WorkerId;
use crate::error::{Error, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) struct Scratch {
    pub path: PathBuf,
    #[cfg(target_os = "linux")]
    record: linux::Record,
}

impl Scratch {
    pub fn new(root: &Path, id: WorkerId) -> Result<Self> {
        let base = root.join("JavaWorker").canonicalize()?;
        if !base.starts_with(root) || cfg!(target_os = "linux") && base.parent() != Some(root) {
            return Err(Error::Security(
                "Java Worker scratch escapes the instance".into(),
            ));
        }
        let path = base.join(format!("java-worker-{id}"));
        #[cfg(target_os = "linux")]
        let record = {
            linux::recover(root, &base);
            linux::Record::create(root, &base, &path, id)?
        };
        #[cfg(not(target_os = "linux"))]
        fs::create_dir(&path)?;
        Ok(Self {
            path,
            #[cfg(target_os = "linux")]
            record,
        })
    }

    #[cfg(target_os = "linux")]
    pub fn ledger(&self) -> &fs::File {
        &self.record.file
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        let result = self.record.remove(&self.path);
        #[cfg(not(target_os = "linux"))]
        let result = fs::remove_dir_all(&self.path);
        if let Err(error) = result {
            log::warn!("Java Worker scratch cleanup failed ({:?})", error.kind());
        }
    }
}

pub(crate) fn recover(root: &Path) {
    #[cfg(target_os = "linux")]
    if let Ok(root) = root.canonicalize()
        && let Ok(base) = root.join("JavaWorker").canonicalize()
        && base.parent() == Some(root.as_path())
    {
        linux::recover(&root, &base);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = root;
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::{
        io::{self, Read, Write},
        os::{
            fd::AsRawFd,
            unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        },
    };

    const OWNER_DIR: &str = ".csl-scratch-ledger";

    fn ledger_directory(base: &Path) -> io::Result<PathBuf> {
        let directory = base.join(OWNER_DIR);
        match fs::DirBuilder::new().mode(0o700).create(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        let metadata = fs::symlink_metadata(&directory)?;
        if !metadata.is_dir()
            || metadata.uid() != unsafe { libc::geteuid() }
            || metadata.mode() & 0o077 != 0
        {
            return Err(invalid());
        }
        Ok(directory)
    }

    fn invalid() -> io::Error {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "unrecognized Java Worker scratch ownership",
        )
    }

    fn ownership(root: &Path, directory: &fs::Metadata, id: WorkerId) -> io::Result<String> {
        let instance = root.metadata()?;
        Ok(format!(
            "csl-worker-v1 {} {} {} {} {id}\n",
            instance.dev(),
            instance.ino(),
            directory.dev(),
            directory.ino()
        ))
    }

    pub(super) struct Record {
        pub file: fs::File,
        path: PathBuf,
        proof: String,
    }

    impl Record {
        pub fn create(root: &Path, base: &Path, scratch: &Path, id: WorkerId) -> io::Result<Self> {
            let path = ledger_directory(base)?.join(id.to_string());
            let mut file = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(&path)?;
            lock(&file)?;
            fs::DirBuilder::new().mode(0o700).create(scratch)?;
            let proof = ownership(root, &fs::symlink_metadata(scratch)?, id)?;
            if let Err(error) = file
                .write_all(proof.as_bytes())
                .and_then(|_| file.sync_data())
            {
                let _ = fs::remove_dir(scratch);
                let _ = fs::remove_file(&path);
                return Err(error);
            }
            Ok(Self { file, path, proof })
        }

        pub fn remove(&self, scratch: &Path) -> io::Result<()> {
            let id = self
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(invalid)?;
            let id = uuid::Uuid::parse_str(id).map_err(|_| invalid())?.simple();
            let root = scratch
                .parent()
                .and_then(Path::parent)
                .ok_or_else(invalid)?;
            match fs::symlink_metadata(scratch) {
                Ok(metadata)
                    if metadata.is_dir() && ownership(root, &metadata, id)? == self.proof =>
                {
                    fs::remove_dir_all(scratch)?;
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                _ => return Err(invalid()),
            }
            match fs::symlink_metadata(&self.path) {
                Ok(metadata) => {
                    let original = self.file.metadata()?;
                    if metadata.dev() != original.dev() || metadata.ino() != original.ino() {
                        return Err(invalid());
                    }
                    fs::remove_file(&self.path)
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error),
            }
        }
    }

    fn lock(file: &fs::File) -> io::Result<()> {
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub(super) fn recover(root: &Path, base: &Path) {
        let Ok(directory) = ledger_directory(base) else {
            return;
        };
        let Ok(entries) = directory.read_dir() else {
            return;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            let Ok(id) = uuid::Uuid::parse_str(name) else {
                continue;
            };
            let id = id.simple();
            if name != id.to_string() {
                continue;
            }
            let path = entry.path();
            let Ok(file) = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(&path)
            else {
                continue;
            };
            let Ok(metadata) = file.metadata() else {
                continue;
            };
            if !metadata.is_file()
                || metadata.nlink() != 1
                || metadata.uid() != unsafe { libc::geteuid() }
                || metadata.mode() & 0o077 != 0
                || lock(&file).is_err()
            {
                continue;
            }
            let mut proof = String::new();
            if (&file).take(512).read_to_string(&mut proof).is_err() {
                continue;
            }
            let scratch = base.join(format!("java-worker-{id}"));
            let Ok(directory) = fs::symlink_metadata(&scratch) else {
                continue;
            };
            if !directory.is_dir()
                || ownership(root, &directory, id).ok().as_deref() != Some(&proof)
            {
                continue;
            }
            let record = Record { file, path, proof };
            // Lock is shared with the guardian, so no active Worker is recovered.
            let _ = record.remove(&scratch);
        }
    }

    #[cfg(test)]
    #[test]
    fn recovery_only_removes_verified_unlocked_scratch() {
        let instance = crate::test_suite::tempfile::tempdir().unwrap();
        let root = instance.path().canonicalize().unwrap();
        let base = root.join("JavaWorker");
        fs::create_dir(&base).unwrap();
        let id = uuid::Uuid::new_v4().simple();
        let path = base.join(format!("java-worker-{id}"));
        let record = Record::create(&root, &base, &path, id).unwrap();
        fs::write(path.join("cached"), b"fixture").unwrap();
        let unrelated = base.join(format!("java-worker-{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir(&unrelated).unwrap();
        recover(&root, &base);
        assert!(path.exists());
        drop(record);
        recover(&root, &base);
        recover(&root, &base);
        assert!(!path.exists());
        assert!(unrelated.is_dir());
    }
}
