//! The last conversation of each crew session, kept so that `up` can resume the crew after its
//! terminals are gone (adapter: reads and writes one file).
//!
//! On herdr-core a role's conversation is recorded on its terminal (`crew.session`), which is
//! enough while the kept terminal lives. Closing the space, removing the terminals or a core
//! that lost them forgets it; this record does not. It lives in the repository's common Git
//! directory, next to the project lock, so it is shared by the main checkout and its worktrees
//! and never shows up in `git status`.
//!
//! Writers: `up` after it starts or resumes an agent, and the agy and Codex hooks once the
//! agent tells them its conversation. Every write is a read-modify-replace under a lock.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{git, lock};

const FILE: &str = "herdr-crew-sessions.json";
const LOCK: &str = "herdr-crew-sessions.lock";
const FORMAT: u32 = 1;
/// A hook must never hang its agent: the lock is only held for one small write.
const LOCK_WAIT: Duration = Duration::from_secs(2);
/// A larger file is not ours (or is broken): it is ignored, and replaced on the next write.
const MAX_FILE: u64 = 256 * 1024;

/// One session's last conversation: the agent kind (`claude`, `codex`, `pi`, `agy`) and what
/// resumes it (Claude's and pi's session id, agy's conversation id, Codex's binding token).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub agent: String,
    pub session: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Records {
    version: u32,
    #[serde(default)]
    sessions: BTreeMap<String, Record>,
}

/// A value `up` may type after an agent's resume option: letters, digits, `-` and `_`.
pub fn valid_session(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn valid_name(name: &str) -> bool {
    valid_session(name) && name.len() <= 64
}

fn path(root: &Path, file: &str) -> Result<PathBuf, String> {
    Ok(git::common_dir(root)?.join(file))
}

/// The recorded sessions of the project; empty when there are none or the file is unreadable.
pub fn read(root: &Path) -> BTreeMap<String, Record> {
    path(root, FILE)
        .ok()
        .and_then(|p| read_file(&p))
        .map(|r| r.sessions)
        .unwrap_or_default()
}

fn read_file(path: &Path) -> Option<Records> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let records: Records = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    (records.version == FORMAT).then(|| Records {
        version: FORMAT,
        sessions: records
            .sessions
            .into_iter()
            .filter(|(name, r)| {
                valid_name(name)
                    && crate::agent::Kind::parse(&r.agent).is_some()
                    && valid_session(&r.session)
            })
            .collect(),
    })
}

/// Records `session` as the last conversation of the crew session `name`.
pub fn record(root: &Path, name: &str, agent: &str, session: &str) -> Result<(), String> {
    if !valid_name(name) || !valid_session(session) || crate::agent::Kind::parse(agent).is_none() {
        return Err(format!("not a session to record: {name} {agent} {session}"));
    }
    let record = Record {
        agent: agent.into(),
        session: session.into(),
    };
    update(root, |sessions| {
        (sessions.get(name) != Some(&record))
            .then(|| sessions.insert(name.to_string(), record))
            .is_some()
    })
}

/// Forgets the recorded conversation of `name` (one that could not be resumed).
pub fn forget(root: &Path, name: &str) -> Result<(), String> {
    update(root, |sessions| sessions.remove(name).is_some())
}

/// Applies `change` to the records under the lock; writes only when it reports a change.
fn update(
    root: &Path,
    change: impl FnOnce(&mut BTreeMap<String, Record>) -> bool,
) -> Result<(), String> {
    let file = path(root, FILE)?;
    let _lock = lock::lock_file(&path(root, LOCK)?, LOCK_WAIT, || {}).map_err(|e| match e {
        lock::Busy::Held => "the session record is busy".to_string(),
        lock::Busy::Error(e) => e,
    })?;
    if fs::symlink_metadata(&file).is_ok_and(|m| !m.is_file()) {
        return Err(format!("{} is not a regular file", file.display()));
    }
    let mut records = read_file(&file).unwrap_or(Records {
        version: FORMAT,
        sessions: BTreeMap::new(),
    });
    if !change(&mut records.sessions) {
        return Ok(());
    }
    let json = serde_json::to_string_pretty(&records).map_err(|e| e.to_string())?;
    // A fresh exclusive temporary, renamed over the record: readers never see half a file.
    let tmp = file.with_extension(format!("json.{}.tmp", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| f.write_all(format!("{json}\n").as_bytes()))
        .and_then(|()| fs::rename(&tmp, &file));
    written.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("could not write {}: {e}", file.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_replace_and_forget_sessions() {
        let root = git::test_repo("sessions-record");
        assert!(read(&root).is_empty());
        record(&root, "lead", "claude", "0f3c-11").unwrap();
        record(&root, "dev", "codex", "0123abcd").unwrap();
        record(&root, "lead", "claude", "0f3c-22").unwrap();
        let all = read(&root);
        assert_eq!(all.len(), 2);
        assert_eq!(all["lead"].session, "0f3c-22");
        assert_eq!(all["dev"].agent, "codex");
        forget(&root, "dev").unwrap();
        assert!(!read(&root).contains_key("dev"));
        // Nothing that could be typed as an option or break the shell line is recorded.
        assert!(record(&root, "lead", "claude", "-x").is_err());
        assert!(record(&root, "lead", "claude", "a b").is_err());
        assert!(record(&root, "../x", "claude", "abc").is_err());
        assert!(record(&root, "lead", "vim", "abc").is_err());
        // Records outside the git status.
        let common = git::common_dir(&root).unwrap();
        assert!(common.join(FILE).is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_broken_record_reads_as_none_and_is_replaced() {
        let root = git::test_repo("sessions-broken");
        let file = git::common_dir(&root).unwrap().join(FILE);
        fs::write(&file, "not json").unwrap();
        assert!(read(&root).is_empty());
        record(&root, "lead", "agy", "conv-1").unwrap();
        assert_eq!(read(&root)["lead"].session, "conv-1");
        let _ = fs::remove_dir_all(&root);
    }
}
