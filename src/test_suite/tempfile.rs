use std::{
    io,
    path::{Path, PathBuf},
};
pub struct TempDir {
    path: PathBuf,
    parent: PathBuf,
}
impl TempDir {
    pub fn path(&self) -> &Path {
        &self.path
    }
}
pub fn tempdir() -> io::Result<TempDir> {
    let parent = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-data");
    std::fs::create_dir_all(&parent)?;
    let parent = parent.canonicalize()?;
    let path = parent.join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&path)?;
    Ok(TempDir { path, parent })
}
impl Drop for TempDir {
    fn drop(&mut self) {
        if self.path.parent() == Some(self.parent.as_path()) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}
