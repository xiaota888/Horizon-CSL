// SPDX-License-Identifier: GPL-3.0-only
use crate::error::Result;
use std::{fs, io::Write, path::Path};

pub(crate) fn write_json(path: &Path, value: &impl serde::Serialize) -> Result<()> {
    let bytes = serde_json::to_vec(value)?;
    replace(path, |file| file.write_all(&bytes))?;
    Ok(())
}

/// Publish a complete file only if nobody already owns the destination.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    atomic_file(path, |file| file.write_all(bytes), |temp, path| {
        fs::hard_link(temp, path)
    })
}

fn replace(
    path: &Path,
    write: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    atomic_file(path, write, |temp, path| fs::rename(temp, path))
}

fn atomic_file(
    path: &Path,
    write: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
    publish: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!("{}.new", uuid::Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = write(&mut file).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| publish(&temp, path));
    match fs::remove_file(temp) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => result.and(Err(error)),
        _ => result,
    }
}

#[cfg(test)]
#[test]
fn concurrent_first_writers_publish_exactly_one_complete_file() {
    let dir = crate::test_suite::tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.json");
    let gate = std::sync::Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let first = scope.spawn(|| { gate.wait(); write_new(&path, b"first") });
        let second = scope.spawn(|| { gate.wait(); write_new(&path, b"second") });
        [first.join().unwrap(), second.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(results.into_iter().filter_map(std::result::Result::err).next().unwrap().kind(),
        std::io::ErrorKind::AlreadyExists);
    assert!(matches!(fs::read(&path).unwrap().as_slice(), b"first" | b"second"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(test)]
#[test]
fn failed_write_preserves_previous_file_and_removes_temp() {
    let dir = crate::test_suite::tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.json");
    fs::write(&path, b"previous").unwrap();
    let error = replace(&path, |file| {
        file.write_all(b"partial")?;
        Err(std::io::Error::from(std::io::ErrorKind::StorageFull))
    })
    .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::StorageFull);
    assert_eq!(fs::read(&path).unwrap(), b"previous");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(test)]
#[test]
fn failed_publication_preserves_previous_file_and_removes_temp() {
    let dir = crate::test_suite::tempfile::tempdir().unwrap();
    let path = dir.path().join("cache.json");
    fs::write(&path, b"previous").unwrap();

    let error = atomic_file(
        &path,
        |file| file.write_all(b"candidate"),
        |temp, destination| {
            assert_eq!(fs::read(temp).unwrap(), b"candidate");
            assert_eq!(fs::read(destination).unwrap(), b"previous");
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
        },
    )
    .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(fs::read(&path).unwrap(), b"previous");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
