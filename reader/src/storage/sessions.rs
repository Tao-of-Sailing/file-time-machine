//! Read-only fallback for a conversation whose live project binding is missing.
//! Keep only session → first checkpoint in memory. Never persist a second catalog.
use super::{fs_at, open_root, project, project_ids, Dir, Error, Result, INVALID};
use crate::fs_at::{Client, FileInfo, Kind};
use crate::recording;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{self, Read};
use std::path::PathBuf;

#[derive(Deserialize)]
struct Index {
    schema: u32,
    rounds: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    session_id: Option<String>,
    checkpoint: Option<String>,
}

#[derive(Default)]
pub(crate) struct Sessions {
    stores: HashMap<String, (FileInfo, HashMap<String, String>)>,
}

impl Sessions {
    fn checkpoint(&mut self, root: &Dir, id: &str, session: &str) -> Result<Option<String>> {
        let dir = fs_at::dir_at(root, id)?;
        fs_at::check_writable_storage(&dir)?;
        let mut file = match fs_at::dir_at(&dir, "exports").and_then(|d| fs_at::read_at(&d, "rounds.json")) {
            Ok(file) => file,
            Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let info = fs_at::file_info(&file)?;
        if info.kind != Kind::File || info.links != 1 {
            return Err(INVALID);
        }
        // rounds.json is atomically replaced on publication. Unchanged stores
        // need no JSON reads, even when different conversations share stdio.
        if let Some((old, sessions)) = self.stores.get(id) {
            if *old == info {
                return Ok(sessions.get(session).cloned());
            }
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let index: Index = crate::store::decode(&bytes)?;
        if index.schema != 1 || fs_at::file_info(&file)? != info {
            return Err(INVALID);
        }
        let mut sessions = HashMap::new();
        for row in index.rounds {
            if let (Some(key), Some(point)) = (row.session_id, row.checkpoint) {
                if !key.is_empty() {
                    sessions.entry(key).or_insert(point);
                }
            }
        }
        let matched = sessions.get(session).cloned();
        self.stores.insert(id.to_owned(), (info, sessions));
        Ok(matched)
    }

    pub(crate) fn find(&mut self, session: &str, client: Client) -> Result<Option<PathBuf>> {
        let Some(root) = open_root(false)? else { return Ok(None) };
        fs_at::lock(&root, false, Some(client))?;
        let mut matched = None;
        for id in project_ids(&root)? {
            if let Some(point) = self.checkpoint(&root, &id, session)? {
                if matched.is_some() {
                    return Ok(None);
                }
                matched = Some((id, point));
            }
        }
        let Some((id, checkpoint)) = matched else { return Ok(None) };
        let point = project(&root, &id)?.point(&checkpoint)?;
        let path = PathBuf::from(point.source);
        if !path.is_absolute() || recording::key(&path) != id || !fs_at::same_location(&path, &path.canonicalize()?) {
            return Ok(None);
        }
        // v1 has no directory inode. A directory born after the original
        // snapshot cannot be its source. Never use a match as write authority.
        let captured = chrono::DateTime::parse_from_rfc3339(&point.captured_at).map_err(|_| INVALID)?;
        if std::fs::metadata(&path)?.created()? > std::time::SystemTime::from(captured) {
            return Ok(None);
        }
        Ok(Some(path))
    }
}
