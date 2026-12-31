//! The folder in which downloaded models lie.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest, Sha256};

use crate::catalog::Part;
use crate::{Error, Model, Result};

#[derive(Clone, Debug)]
pub struct Store {
    folder: PathBuf,
}

/// The fingerprint of a file, as in `Part::print`.
pub(crate) fn print_of(path: &Path, done: &AtomicU64) -> Result<String> {
    let mut file = File::open(path)?;
    let mut sum = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        sum.update(&buffer[..n]);
        done.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn size_of(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |m| m.len())
}

impl Store {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn path(&self, part: &Part) -> PathBuf {
        self.folder.join(part.name)
    }

    /// Where a file grows while it is being downloaded.
    pub(crate) fn growing(&self, part: &Part) -> PathBuf {
        self.folder.join(format!("{}.part", part.name))
    }

    fn has_part(&self, part: &Part) -> bool {
        size_of(&self.path(part)) == part.size
    }

    /// Whether all files of a model are here. Their contents were checked
    /// when they came.
    pub fn has(&self, model: Model) -> bool {
        model.about().parts.iter().all(|p| self.has_part(p))
    }

    /// The files of a model that are not here yet.
    pub fn missing(&self, model: Model) -> Vec<&'static Part> {
        let parts = model.about().parts.iter();
        parts.filter(|p| !self.has_part(p)).collect()
    }

    /// The paths of a model's files, in the order of the catalog.
    pub fn files(&self, model: Model) -> Result<Vec<PathBuf>> {
        if !self.has(model) {
            return Err(Error::Missing);
        }
        Ok(model.about().parts.iter().map(|p| self.path(p)).collect())
    }

    /// Deletes a model and what was left of an unfinished download.
    pub fn remove(&self, model: Model) -> Result<()> {
        for part in model.about().parts {
            for path in [self.path(part), self.growing(part)] {
                if path.exists() {
                    fs::remove_file(path)?;
                }
            }
        }
        Ok(())
    }

    /// Checks a file that has come in full and puts it in its place. One
    /// that is not what its makers published is deleted.
    pub(crate) fn accept(&self, part: &Part) -> Result<()> {
        let path = self.growing(part);
        let good = size_of(&path) == part.size
            && print_of(&path, &AtomicU64::new(0))?.eq_ignore_ascii_case(part.print);
        if !good {
            fs::remove_file(path)?;
            return Err(Error::Damaged);
        }
        fs::rename(path, self.path(part))?;
        Ok(())
    }

    /// Takes a copy of a file that was downloaded in another way.
    pub fn adopt(&self, file: &Path) -> Result<Model> {
        let (model, part) = Model::with_file(size_of(file)).ok_or(Error::Damaged)?;
        let print = print_of(file, &AtomicU64::new(0))?;
        if !print.eq_ignore_ascii_case(part.print) {
            return Err(Error::Damaged);
        }
        fs::create_dir_all(&self.folder)?;
        let growing = self.growing(part);
        fs::copy(file, &growing)?;
        fs::rename(growing, self.path(part))?;
        Ok(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("photogon-ai-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).map_or_else(|e| panic!("{e}"), |()| dir)
    }

    #[test]
    fn a_fingerprint_is_the_published_one_for_abc() {
        let dir = folder("print");
        let file = dir.join("abc");
        assert!(fs::write(&file, "abc").is_ok());
        let print = print_of(&file, &AtomicU64::new(0)).unwrap_or_default();
        assert_eq!(
            print,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(fs::remove_dir_all(dir).is_ok());
    }

    #[test]
    fn a_wrong_file_is_neither_taken_nor_kept() {
        const PART: Part = Part {
            name: "small",
            from: "https://example.org/small",
            size: 3,
            print: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        let dir = folder("wrong");
        let store = Store::new(&dir);
        assert!(fs::write(store.growing(&PART), "abd").is_ok());
        assert!(matches!(store.accept(&PART), Err(Error::Damaged)));
        assert!(!store.growing(&PART).exists() && !store.has_part(&PART));
        assert!(fs::write(store.growing(&PART), "abc").is_ok());
        assert!(store.accept(&PART).is_ok() && store.has_part(&PART));
        assert!(fs::write(dir.join("other"), "abc").is_ok());
        assert!(store.adopt(&dir.join("other")).is_err(), "of no model");
        assert!(!store.has(Model::Fill));
        assert!(matches!(store.files(Model::Fill), Err(Error::Missing)));
        assert!(fs::remove_dir_all(dir).is_ok());
    }
}
