//! One atomically replaced Markdown document per note, isolated by instance.
use crate::model::{Action, Note, Request};
use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, PartialEq)]
pub struct FileStamp {
    modified: std::time::SystemTime,
    size: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(unix)]
    changed: (i64, i64),
}
impl FileStamp {
    fn read(meta: &fs::Metadata) -> std::io::Result<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            modified: meta.modified()?,
            size: meta.len(),
            #[cfg(unix)]
            inode: meta.ino(),
            #[cfg(unix)]
            changed: (meta.ctime(), meta.ctime_nsec()),
        })
    }
}

/// Replace a JSON file in an existing directory only after its contents reach disk.
pub(crate) fn replace_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let parent = path.parent().ok_or("저장할 디렉터리가 없습니다")?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, value).map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

fn entry_type_is_directory(path: &Path) -> Result<bool, String> {
    fs::symlink_metadata(path)
        .map(|m| m.is_dir())
        .map_err(|e| e.to_string())
}
pub struct Store(pub PathBuf);
#[derive(Serialize, Deserialize)]
struct Metadata {
    #[serde(default)]
    capture: Option<crate::capture::ImageNote>,
    title: String,
    color: String,
    status: String,
    source_path: Option<String>,
    updated_at: u64,
    revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    change_base: Option<String>,
}
static SERIAL: AtomicU64 = AtomicU64::new(0);
const CURRENT_HEADER: &str = "<!-- jajan-v1\n";
const LEGACY_HEADER: &str = "<!-- agent-gibbon-v1\n";
impl Store {
    pub fn new(root: PathBuf, instance: Option<&str>) -> Self {
        Self(match instance {
            Some(id) => root.join("notes").join(id).join("docs"),
            None => root.join("jajan").join("docs"),
        })
    }
    pub fn path(&self, id: &str) -> PathBuf {
        // Escape uppercase only: readable IDs without case collisions on macOS.
        let reserved = cfg!(windows)
            && matches!(
                id.to_ascii_lowercase().as_str(),
                "con"
                    | "prn"
                    | "aux"
                    | "nul"
                    | "com1"
                    | "com2"
                    | "com3"
                    | "com4"
                    | "com5"
                    | "com6"
                    | "com7"
                    | "com8"
                    | "com9"
                    | "lpt1"
                    | "lpt2"
                    | "lpt3"
                    | "lpt4"
                    | "lpt5"
                    | "lpt6"
                    | "lpt7"
                    | "lpt8"
                    | "lpt9"
            );
        let name: String = id
            .bytes()
            .map(|b| {
                if b.is_ascii_uppercase() || reserved {
                    format!("~{b:02x}")
                } else {
                    char::from(b).to_string()
                }
            })
            .collect();
        self.0.join(name).join("index.md")
    }
    pub fn save(&self, id: &str, note: &Note) -> Result<(), String> {
        self.save_checked(id, note, None)
    }

    pub(crate) fn save_checked(
        &self,
        id: &str,
        note: &Note,
        expected: Option<&FileStamp>,
    ) -> Result<(), String> {
        let _timing = crate::telemetry::Timing::new("storage.save");
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let path = self.path(id);
            let mut builder = fs::DirBuilder::new();
            builder.recursive(true);
            #[cfg(unix)]
            builder.mode(0o700);
            builder.create(path.parent().ok_or("메모 폴더가 없습니다")?)?;
            let meta = Metadata {
                capture: note.capture.clone(),
                title: note.title.clone(),
                color: note.color.clone(),
                status: note.status.clone(),
                source_path: note.source_path.clone(),
                updated_at: note.updated_at,
                revision: note.revision,
                change_base: note.change_base.clone(),
            };
            let metadata = serde_json::to_string(&meta)?
                .replace('<', "\\u003c")
                .replace('>', "\\u003e");
            let temp = path.with_extension(format!(
                "{}-{}.tmp",
                std::process::id(),
                SERIAL.fetch_add(1, Ordering::Relaxed)
            ));
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            options.mode(0o600);
            let mut file = options.open(&temp)?;
            let result = (|| -> Result<(), Box<dyn std::error::Error>> {
                write!(file, "{CURRENT_HEADER}{metadata}\n-->\n{}", note.markdown)?;
                file.sync_all()?;
                if let Some(expected) = expected {
                    if &FileStamp::read(&fs::symlink_metadata(&path)?)? != expected {
                        return Err("메모가 외부에서 갱신되었습니다".into());
                    }
                }
                fs::rename(&temp, &path)?;
                Ok(())
            })();
            if result.is_err() {
                let _ = fs::remove_file(temp);
            }
            result
        })();
        result.map_err(|e| format!("메모 저장 실패: {e}"))
    }
    /// Import only the body. The file header may have been copied from an older revision.
    pub fn refresh_body(&self, id: &str, note: &mut Note) -> Result<(), String> {
        if note.capture.is_some() {
            return Ok(());
        }
        let read_error = |e: std::io::Error| format!("메모 읽기 실패: {e}");
        let path = self.path(id);
        let metadata = fs::symlink_metadata(&path).map_err(read_error)?;
        if !metadata.is_file() {
            return Err("메모 읽기 실패: 일반 파일이 아닙니다".into());
        }
        let stamp = FileStamp::read(&metadata).map_err(read_error)?;
        if note.disk_stamp.as_ref() == Some(&stamp) {
            return Ok(());
        }
        let mut file = fs::File::open(path).map_err(read_error)?;
        let mut text = String::new();
        file.read_to_string(&mut text).map_err(read_error)?;
        if FileStamp::read(&file.metadata().map_err(read_error)?).map_err(read_error)? != stamp {
            return Err("메모 읽기 실패: 저장 중입니다. 다시 시도하세요".into());
        }
        let record = text
            .strip_prefix(CURRENT_HEADER)
            .or_else(|| text.strip_prefix(LEGACY_HEADER));
        let (metadata, body) = if let Some(record) = record {
            let (header, body) = record
                .split_once("\n-->\n")
                .ok_or("메모 읽기 실패: 메타데이터가 완성되지 않았습니다")?;
            let meta: Metadata =
                serde_json::from_str(header).map_err(|e| format!("메모 읽기 실패: {e}"))?;
            (Some(meta), body)
        } else {
            (None, text.as_str())
        };
        let title = metadata
            .as_ref()
            .and_then(|m| (m.title != note.title).then(|| m.title.clone()));
        let color = metadata
            .as_ref()
            .and_then(|m| (m.color != note.color).then(|| m.color.clone()));
        let status = metadata
            .as_ref()
            .and_then(|m| (m.status != note.status).then(|| m.status.clone()));
        let markdown = (body != note.markdown).then(|| body.to_owned());
        if markdown.is_some() || title.is_some() || color.is_some() || status.is_some() {
            let source_path = markdown.as_ref().and(note.source_path.clone());
            note.apply(&Request {
                action: Action::Update,
                id: Some(id.into()),
                markdown,
                source_path,
                color,
                title,
                status,
                change_mode: None,
                highlight: None,
                url: None,
            })
            .map_err(|e| format!("메모 읽기 실패: {e}"))?;
        }
        note.disk_stamp = Some(stamp);
        Ok(())
    }
    pub fn acknowledge_changes(&self, id: &str, note: &mut Note) -> Result<(), String> {
        let mut next = note.clone();
        next.acknowledge_changes();
        next.completion_html = None;
        self.save_checked(id, &next, note.disk_stamp.as_ref())?;
        *note = next;
        Ok(())
    }

    pub fn save_edit(
        &self,
        id: &str,
        note: &mut Note,
        markdown: String,
        revision: u64,
    ) -> Result<(), String> {
        let mut next = note.clone();
        next.save_edit(markdown, revision)?;
        next.completion_html = None;
        // A successful direct edit confirms the complete content the user just saved.
        next.acknowledge_changes();
        if let Err(error) = self.save_checked(id, &next, note.disk_stamp.as_ref()) {
            if let Some(path) = &note.source_path {
                crate::source::save(path, &next.markdown, &note.markdown)
                    .map_err(|rollback| format!("{error}; 원본 복구 실패: {rollback}"))?;
            }
            return Err(error);
        }
        *note = next;
        Ok(())
    }
    pub fn load(&self) -> Result<BTreeMap<String, Note>, String> {
        let _timing = crate::telemetry::Timing::new("storage.load");
        let mut notes = BTreeMap::new();
        if !self.0.exists() {
            return Ok(notes);
        }
        for entry in fs::read_dir(&self.0).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if !entry_type_is_directory(&path)? {
                continue;
            }
            // Retired project directories stay private even if their old terminal
            // metadata is missing; never parse project index.md as an app note.
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(crate::model::retired_agent_id)
            {
                continue;
            }
            // Agent project files are not application-owned Markdown records.
            if path.file_name().is_some_and(|name| {
                self.0
                    .join(".jajan-terminals")
                    .join(name)
                    .with_extension("json")
                    .is_file()
            }) {
                continue;
            }
            let path = path.join("index.md");
            if !path.exists() {
                continue;
            }
            let (id, note) = Self::read(&path, false)
                .map_err(|e| format!("메모 복원 실패 ({}): {e}", path.display()))?;
            notes.insert(id, note);
        }
        Ok(notes)
    }
    pub fn migrate_from(&self, legacy: &Path) -> Result<(), String> {
        if !legacy.exists() {
            return Ok(());
        }
        for entry in fs::read_dir(legacy).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().and_then(|s| s.to_str()) != Some("md") {
                continue;
            }
            let (id, note) = Self::read(&path, true)?;
            if !self.path(&id).exists() {
                self.save(&id, &note)?;
            }
        }
        Ok(())
    }
    fn read(path: &Path, legacy: bool) -> Result<(String, Note), String> {
        let name = if legacy {
            path.file_stem()
        } else {
            path.parent().and_then(Path::file_name)
        }
        .and_then(|s| s.to_str())
        .ok_or("잘못된 파일명")?;
        if !name.is_ascii() {
            return Err("잘못된 파일명".into());
        }
        let id = if legacy {
            if name.len() % 2 != 0 {
                return Err("잘못된 파일명".into());
            }
            let bytes = (0..name.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&name[i..i + 2], 16))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            String::from_utf8(bytes).map_err(|e| e.to_string())?
        } else {
            let mut id = String::new();
            let mut chars = name.chars();
            while let Some(c) = chars.next() {
                if c == '~' {
                    let hex: String = chars.by_ref().take(2).collect();
                    if hex.len() != 2 {
                        return Err("잘못된 폴더명".into());
                    }
                    let b = u8::from_str_radix(&hex, 16).map_err(|e| e.to_string())?;
                    if !b.is_ascii_alphanumeric() {
                        return Err("잘못된 폴더명".into());
                    }
                    id.push(char::from(b));
                } else {
                    id.push(c);
                }
            }
            id
        };
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        if !legacy && !text.starts_with(CURRENT_HEADER) && !text.starts_with(LEGACY_HEADER) {
            let mut note = Note::default();
            note.apply(&Request {
                action: Action::Open,
                id: Some(id.clone()),
                title: Some(id.clone()),
                markdown: Some(text),
                source_path: None,
                color: None,
                status: None,
                change_mode: None,
                highlight: None,
                url: None,
            })?;
            return Ok((id, note));
        }
        let (header, markdown) = text
            .strip_prefix(CURRENT_HEADER)
            .or_else(|| text.strip_prefix(LEGACY_HEADER))
            .and_then(|s| s.split_once("\n-->\n"))
            .ok_or("저장 형식을 확인하세요")?;
        let meta: Metadata = serde_json::from_str(header).map_err(|e| e.to_string())?;
        let mut note = Note::default();
        note.apply(&Request {
            url: None,
            action: Action::Open,
            id: Some(id.clone()),
            color: Some(meta.color),
            title: Some(meta.title),
            status: Some(meta.status),
            change_mode: None,
            highlight: None,
            source_path: meta.source_path,
            markdown: Some(markdown.into()),
        })?;
        note.capture = meta.capture;
        note.updated_at = meta.updated_at;
        note.revision = meta.revision.max(1);
        note.restore_change_base(meta.change_base)?;
        Ok((id, note))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completion_emphasis_is_ephemeral_but_completed_markdown_is_persisted() {
        let root = tempfile::tempdir().unwrap();
        let store = Store(root.path().into());
        let mut note = Note::default();
        for body in ["- [ ] A", "- [x] A"] {
            note.apply(&serde_json::from_value(serde_json::json!({
                "action":"update", "markdown":body, "change_mode":"replace", "highlight":"newly-completed"
            })).unwrap()).unwrap();
        }
        assert!(note.completion_html.is_some());
        store.save("completion", &note).unwrap();
        let restored = Store::read(&store.path("completion"), false).unwrap().1;
        assert_eq!(restored.markdown, "- [x] A");
        assert!(restored.completion_html.is_none());
        assert!(!restored.has_pending_changes());
    }

    #[test]
    fn retired_project_without_terminal_metadata_is_preserved_and_not_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store(dir.path().to_path_buf());
        let project = dir.path().join("agent-123");
        fs::create_dir(&project).unwrap();
        let index = project.join("index.md");
        fs::write(&index, "user project without application metadata").unwrap();
        store.save("ordinary", &Note::default()).unwrap();
        for _ in 0..2 {
            let notes = store.load().unwrap();
            assert_eq!(notes.len(), 1);
            assert!(notes.contains_key("ordinary"));
        }
        assert_eq!(
            fs::read_to_string(index).unwrap(),
            "user project without application metadata"
        );
        assert!(!dir.path().join(".jajan-terminals").exists());
    }

    #[test]
    fn cumulative_baseline_survives_restart_and_confirmation_is_transactional() {
        let root = std::env::temp_dir().join(format!("jajan-baseline-{}", std::process::id()));
        let store = Store(root.clone());
        let mut note = Note::default();
        for body in ["원본\n", "중간\n", "최종\n"] {
            note.apply(
                &serde_json::from_value(serde_json::json!({
                    "action": "update", "markdown": body
                }))
                .unwrap(),
            )
            .unwrap();
        }
        store.save("pending", &note).unwrap();
        let mut restored = store.load().unwrap().remove("pending").unwrap();
        assert_eq!(restored.change_base.as_deref(), Some("원본\n"));
        assert_eq!(restored.change_html, note.change_html);
        assert!(!restored.change_html.contains("중간"));
        let blocked = root.join("blocked");
        fs::write(&blocked, "not a directory").unwrap();
        assert!(Store(blocked)
            .acknowledge_changes("pending", &mut restored)
            .is_err());
        assert!(restored.has_pending_changes());
        assert_eq!(restored.change_base, note.change_base);
        store.acknowledge_changes("pending", &mut restored).unwrap();
        let mut confirmed = store.load().unwrap().remove("pending").unwrap();
        assert!(!confirmed.has_pending_changes());
        assert_eq!(confirmed.revision, note.revision);
        assert_eq!(confirmed.markdown, note.markdown);
        confirmed
            .save_edit("확인 후\n".into(), confirmed.revision)
            .unwrap();
        assert_eq!(confirmed.change_base.as_deref(), Some("최종\n"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn direct_save_confirms_pending_diff_even_when_text_is_unchanged() {
        let root = std::env::temp_dir().join(format!("jajan-direct-edit-{}", std::process::id()));
        let store = Store(root.clone());
        let mut note = Note::default();
        for body in ["원본", "외부 변경"] {
            note.apply(
                &serde_json::from_value(serde_json::json!({
                    "action": "update", "markdown": body
                }))
                .unwrap(),
            )
            .unwrap();
        }
        assert!(note.has_pending_changes());
        let revision = note.revision;
        store
            .save_edit("direct", &mut note, "외부 변경".into(), revision)
            .unwrap();
        assert!(!note.has_pending_changes());
        assert!(!store.load().unwrap()["direct"].has_pending_changes());
        note.apply(
            &serde_json::from_value(serde_json::json!({
                "action": "update", "markdown": "다음 외부 변경"
            }))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(note.change_base.as_deref(), Some("외부 변경"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn windows_reserved_ids_roundtrip_without_case_collisions() {
        let root = std::env::temp_dir().join(format!("jajan-reserved-{}", std::process::id()));
        let store = Store(root.clone());
        let ids = ["con", "CON", "Con", "aux", "nul", "prn", "com1", "lpt9"];
        for id in ids {
            let note = Note {
                markdown: id.into(),
                ..Note::default()
            };
            store.save(id, &note).unwrap();
            store.save(id, &note).unwrap();
        }
        let notes = store.load().unwrap();
        assert_eq!(notes.len(), ids.len());
        for id in ids {
            assert_eq!(notes[id].markdown, id);
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn roundtrip_and_isolation() {
        let root = std::env::temp_dir().join(format!("jajan-store-{}", std::process::id()));
        let store = Store::new(root.clone(), None);
        let mut note = Note {
            markdown: "# 한글\n- [x] 저장\n<!-- 본문 -->\n".into(),
            title: "제목 -->\n".into(),
            ..Note::default()
        };
        store.save("Ab", &note).unwrap();
        assert_eq!(store.path("ab"), root.join("jajan/docs/ab/index.md"));
        assert_ne!(store.path("Ab"), store.path("ab"));
        fs::write(
            store.path("Ab").parent().unwrap().join("asset.png"),
            b"untouched",
        )
        .unwrap();
        note.markdown = String::new();
        store.save("ab", &note).unwrap();
        let legacy = root.join("legacy");
        fs::create_dir_all(&legacy).unwrap();
        // The old writer used this header and had no capture or change_base fields.
        let legacy_document = concat!(
            "<!-- agent-gibbon-v1\n",
            r##"{"title":"이전 제목","color":"#20252e","status":"대기","source_path":null,"updated_at":123,"revision":4}"##,
            "\n-->\n# 한글\n- [x] 저장\n<!-- 본문 -->\n"
        );
        fs::write(legacy.join("4162.md"), legacy_document).unwrap();
        let migrated = Store(root.join("migrated"));
        migrated.migrate_from(&legacy).unwrap();
        assert!(fs::read_to_string(migrated.path("Ab"))
            .unwrap()
            .starts_with("<!-- jajan-v1\n"));
        let restored = migrated.load().unwrap();
        assert_eq!(
            restored["Ab"].markdown,
            "# 한글\n- [x] 저장\n<!-- 본문 -->\n"
        );
        assert_eq!(restored["Ab"].title, "이전 제목");
        assert_eq!(restored["Ab"].updated_at, 123);
        assert_eq!(restored["Ab"].revision, 4);
        migrated.save("Ab", &note).unwrap();
        migrated.migrate_from(&legacy).unwrap();
        assert_eq!(migrated.load().unwrap()["Ab"].markdown, "");
        assert_eq!(
            fs::read_to_string(legacy.join("4162.md")).unwrap(),
            legacy_document
        );
        note.capture = Some(crate::capture::ImageNote {
            x: -200.0,
            y: 50.0,
            width: 320.0,
            height: 180.0,
        });
        store.save("image", &note).unwrap();
        let image = store
            .load()
            .unwrap()
            .remove("image")
            .unwrap()
            .capture
            .unwrap();
        assert_eq!(
            (image.x, image.y, image.width, image.height),
            (-200.0, 50.0, 320.0, 180.0)
        );
        fs::remove_file(store.path("image")).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.len(), 2);
        assert!(loaded["Ab"].markdown.starts_with("# 한글"));
        assert_eq!(loaded["Ab"].title, note.title);
        assert_eq!(loaded["ab"].markdown, "");
        assert!(Store::new(root.clone(), Some("dev-test"))
            .load()
            .unwrap()
            .is_empty());
        fs::write(store.path("Ab"), "plain markdown").unwrap();
        let imported = store.load().unwrap();
        assert_eq!(imported["Ab"].markdown, "plain markdown");
        assert_eq!(imported["ab"].markdown, "");
        fs::write(store.path("Ab"), format!("{CURRENT_HEADER}broken\n-->\n")).unwrap();
        assert!(store.load().is_err());
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod failure_tests {
    use super::*;
    #[test]
    fn edit_persists_and_failed_store_rolls_back_source_and_memory() {
        let root = std::env::temp_dir().join(format!("jajan-edit-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source.md");
        fs::write(&source, "old").unwrap();
        let mut note = Note {
            markdown: "old".into(),
            source_path: Some(source.to_str().unwrap().into()),
            ..Note::default()
        };
        let store = Store::new(root.clone(), None);
        store.save_edit("edit", &mut note, "new".into(), 0).unwrap();
        let restored = store.load().unwrap();
        assert_eq!(restored["edit"].markdown, "new");
        assert!(!note.has_pending_changes());
        assert!(!restored["edit"].has_pending_changes());
        assert_eq!(note.change_html, note.html);
        assert_eq!(fs::read_to_string(&source).unwrap(), "new");
        assert!(store
            .save_edit("edit", &mut note, "stale".into(), 0)
            .is_err());
        let blocked = root.join("blocked");
        fs::write(&blocked, "file").unwrap();
        assert!(Store(blocked)
            .save_edit("edit", &mut note, "failed".into(), 1)
            .is_err());
        assert_eq!(note.markdown, "new");
        assert_eq!(fs::read_to_string(&source).unwrap(), "new");
        fs::remove_dir_all(root).unwrap();
    }
}
