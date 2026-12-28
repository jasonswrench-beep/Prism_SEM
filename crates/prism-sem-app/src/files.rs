//! What keeps two windows from undoing each other's work on one project file.
//!
//! Each window is a program of its own. While it has a project open it holds a lock, on an empty file named after the
//! project in the program's own folder, so that another window can say that the project is already open. The system lets
//! go of the lock when a window ends, however it ends. The lock is only for that notice: what protects the file is that a
//! project remembers what was in its file when it was read or written, and isn't saved over anything else unasked.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

use crate::project::fingerprint;

/// What is in a file now; None when there is no file, or it can't be read.
pub fn on_disk(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|b| fingerprint(&b))
}

/// Whether two paths lead to the same file, however they are written.
pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// A window's share in the lock of an open project. Dropping it lets go.
#[derive(Debug)]
pub struct Held {
    file: PathBuf,
    lock: File,
}

impl Drop for Held {
    fn drop(&mut self) {
        // The last window to let go takes the file away.
        if self.lock.unlock().is_ok() && self.lock.try_lock().is_ok() {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

fn lock_file(dir: &Path, project: &Path) -> Option<(PathBuf, File)> {
    let real = project.canonicalize().ok()?;
    let file = dir.join(format!("open-{}.lock", fingerprint(real.to_string_lossy().as_bytes())));
    std::fs::create_dir_all(dir).ok()?;
    let lock = File::options().create(true).truncate(false).read(true).write(true).open(&file).ok()?;
    Some((file, lock))
}

/// Says that this window has the project open. Several windows can; None when it can't be said.
pub fn hold(dir: &Path, project: &Path) -> Option<Held> {
    let (file, lock) = lock_file(dir, project)?;
    lock.try_lock_shared().ok()?;
    Some(Held { file, lock })
}

/// Whether any window has the project open.
pub fn is_held(dir: &Path, project: &Path) -> bool {
    let Some((file, lock)) = lock_file(dir, project) else { return false };
    match lock.try_lock() {
        Ok(()) => {
            drop(Held { file, lock });
            false
        }
        Err(e) => matches!(e, TryLockError::WouldBlock),
    }
}
