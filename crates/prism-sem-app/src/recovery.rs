//! Copies of unsaved work, for the next start after a crash. Adapted from Prism Statistics.
//!
//! While a project has unsaved changes, the window calls `autosave` every half minute. It writes the project to a folder
//! of the program's own as `recovery-<instance>.psem`, beside a note of which file it came from and when. The note's
//! heartbeat is renewed on each call, so the copy of a window still running is never offered to another.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::project::{self, Project};
use crate::Session;

/// A copy whose heartbeat is older than this many seconds belongs to a window that is no longer running.
const STALE_AFTER: u64 = 120;

#[derive(Debug, Clone)]
pub struct Recovery {
    pub(crate) dir: PathBuf,
    /// This window's name among the copies (its process id).
    instance: String,
    /// The edit the copy on disk is of, and when it was written.
    saved: Option<(u64, u64)>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Note {
    instance: String,
    name: String,
    path: Option<String>,
    /// What was in that file when this window last read or wrote it.
    #[serde(default)]
    disk: Option<String>,
    saved_at: u64,
    heartbeat: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Recovery {
    pub fn new(dir: PathBuf) -> Self {
        Recovery { dir, instance: std::process::id().to_string(), saved: None }
    }

    fn files(&self, instance: &str) -> (PathBuf, PathBuf) {
        let safe: String = instance.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        (self.dir.join(format!("recovery-{safe}.{}", project::EXTENSION)), self.dir.join(format!("recovery-{safe}.json")))
    }

    fn remove(&self, instance: &str) {
        let (data, note) = self.files(instance);
        let _ = std::fs::remove_file(data);
        let _ = std::fs::remove_file(note);
    }

    /// The copies left by windows that are no longer running, newest first.
    fn list(&self) -> Vec<Value> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        let mut notes: Vec<Note> = entries
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| serde_json::from_slice::<Note>(&std::fs::read(e.path()).ok()?).ok())
            .filter(|n| n.instance != self.instance && now().saturating_sub(n.heartbeat) >= STALE_AFTER && self.files(&n.instance).0.is_file())
            .collect();
        notes.sort_by_key(|n| std::cmp::Reverse(n.saved_at));
        notes.iter().map(|n| json!({ "id": n.instance, "name": n.name, "path": n.path, "seconds_ago": now().saturating_sub(n.saved_at) })).collect()
    }
}

impl Session {
    /// Writes the recovery copy when there is unsaved work it doesn't have yet; with nothing unsaved, removes it.
    pub(crate) fn autosave(&mut self) -> Result<Value, String> {
        let Some(mut r) = self.recovery.clone() else { return Ok(json!({ "saved": false })) };
        if !self.dirty {
            self.clear_recovery();
            return Ok(json!({ "saved": false }));
        }
        std::fs::create_dir_all(&r.dir).map_err(|e| format!("The recovery folder could not be made: {e}"))?;
        let (data, note) = r.files(&r.instance);
        let fresh = r.saved.filter(|(edit, _)| *edit == self.edits && data.is_file());
        let (edit, at) = match fresh {
            Some(s) => s,
            None => {
                project::write_atomic(&data, &self.project.to_bytes()?)?;
                (self.edits, now())
            }
        };
        r.saved = Some((edit, at));
        let n = Note { instance: r.instance.clone(), name: self.name(), path: self.path.as_ref().map(|p| p.to_string_lossy().into_owned()), disk: self.disk.clone(), saved_at: at, heartbeat: now() };
        project::write_atomic(&note, &serde_json::to_vec(&n).map_err(|e| e.to_string())?)?;
        self.recovery = Some(r);
        Ok(json!({ "saved": fresh.is_none() }))
    }

    pub(crate) fn clear_recovery(&mut self) {
        if let Some(r) = &mut self.recovery {
            r.remove(&r.instance);
            r.saved = None;
        }
    }

    pub(crate) fn recovery_list(&self) -> Vec<Value> {
        self.recovery.as_ref().map_or_else(Vec::new, Recovery::list)
    }

    /// Opens a copy as unsaved work, so the person decides where it goes, or throws it away.
    pub(crate) fn recover(&mut self, id: &str, open: bool) -> Result<(), String> {
        let r = self.recovery.clone().filter(|r| r.instance != id).ok_or("That copy can't be opened here.")?;
        if open {
            let (data, note) = r.files(id);
            let bytes = std::fs::read(&data).map_err(|e| format!("The recovered copy could not be opened: {e}"))?;
            let project = Project::from_bytes(&bytes)?;
            let note: Option<Note> = std::fs::read(&note).ok().and_then(|b| serde_json::from_slice(&b).ok());
            let (path, disk) = note.map_or((None, None), |n| (n.path.map(PathBuf::from), n.disk));
            self.replace(project, path);
            // The file may have been saved by another window since this copy was made.
            self.disk = disk.or_else(|| self.disk.take());
            self.changed();
            self.autosave()?;
        }
        r.remove(id);
        Ok(())
    }
}
