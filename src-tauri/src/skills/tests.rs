use super::*;
use std::io::Write;

struct Fixture {
    _tempdir: tempfile::TempDir,
    service: Service,
}
impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let bin = dir.path().join("bin");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&bin).unwrap();
        let service = Service {
            root: dir.path().join("state"),
            environment: Environment {
                home: home.clone(),
                paths: vec![bin],
                claude_root: home.join(".claude/skills"),
            },
            revision: "release-1".into(),
        };
        Self {
            _tempdir: dir,
            service,
        }
    }
    fn agent(&self, name: &str) {
        let path = self.service.environment.paths[0].join(if cfg!(windows) {
            format!("{name}.cmd")
        } else {
            name.into()
        });
        fs::write(&path, "not a runnable program").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    fn installed(&self, id: &str) -> PathBuf {
        self.service
            .environment
            .home
            .join(".agents/skills")
            .join(id)
    }
    fn config(&self) -> Config {
        load(&self.service.root).unwrap()
    }
}
#[test]
fn default_is_off_and_enabling_installs_all_detected_agents_without_execution() {
    let f = Fixture::new();
    assert!(f.service.list().unwrap().skills.iter().all(|s| !s.enabled));
    assert!(f.service.set("jajan", true).is_err());
    f.agent("codex");
    f.agent("claude");
    let snapshot = f.service.set("jajan", true).unwrap();
    assert!(snapshot.skills[0].enabled);
    assert!(!snapshot.skills[1].enabled);
    for root in [
        f.installed("jajan"),
        f.service.environment.claude_root.join("jajan"),
    ] {
        assert_eq!(
            fs::read_to_string(root.join("SKILL.md")).unwrap(),
            catalog()[0].markdown
        );
        assert!(owned(&root));
    }
    assert_eq!(f.config().skills["jajan"].placements.len(), 2);
}
#[test]
fn explicit_on_overwrites_local_changes_but_ordinary_start_does_not() {
    let f = Fixture::new();
    f.agent("codex");
    f.service.set("jajan", true).unwrap();
    let path = f.installed("jajan").join("SKILL.md");
    fs::write(&path, "local edits").unwrap();
    f.service.list().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "local edits");
    f.service.set("jajan", true).unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), catalog()[0].markdown);
}
#[test]
fn upgrade_overwrites_only_on_skills_preserves_choices_and_retries_failures() {
    let mut f = Fixture::new();
    f.agent("codex");
    f.service.set("jajan", true).unwrap();
    let off = f.installed("jajan-progress");
    fs::create_dir_all(&off).unwrap();
    fs::write(off.join("SKILL.md"), "user owned off skill").unwrap();
    fs::write(f.installed("jajan").join("SKILL.md"), "local edits").unwrap();
    f.service.revision = "release-2".into();
    let root = f.service.environment.home.join(".agents/skills");
    let moved = f.service.environment.home.join("old-root");
    fs::rename(&root, &moved).unwrap();
    fs::write(&root, "blocked").unwrap();
    let failed = f.service.list().unwrap();
    assert!(failed.skills[0].enabled);
    assert!(failed.feedback.is_some());
    assert_eq!(f.config().skills["jajan"].revision, "release-1");
    fs::remove_file(&root).unwrap();
    fs::rename(moved, &root).unwrap();
    assert!(f.service.list().unwrap().feedback.is_none());
    assert_eq!(f.config().skills["jajan"].revision, "release-2");
    assert_eq!(
        fs::read_to_string(f.installed("jajan").join("SKILL.md")).unwrap(),
        catalog()[0].markdown
    );
    assert_eq!(
        fs::read_to_string(off.join("SKILL.md")).unwrap(),
        "user owned off skill"
    );
}
#[test]
fn off_removes_only_receipted_copies_and_never_reactivates_on_upgrade() {
    let mut f = Fixture::new();
    f.agent("codex");
    f.service.set("jajan", true).unwrap();
    f.service.set("jajan-progress", true).unwrap();
    f.service.set("jajan", false).unwrap();
    assert!(!installer::entry_exists(&f.installed("jajan")).unwrap());
    assert!(f.installed("jajan-progress").join("SKILL.md").exists());
    f.service.revision = "release-2".into();
    f.service.list().unwrap();
    assert!(!f.config().skills["jajan"].enabled);
    assert!(!installer::entry_exists(&f.installed("jajan")).unwrap());
    assert!(f.config().skills["jajan-progress"].enabled);
}
#[test]
fn new_agent_receives_on_skills_on_next_reconciliation() {
    let f = Fixture::new();
    f.agent("codex");
    f.service.set("jajan", true).unwrap();
    f.agent("claude");
    f.service.list().unwrap();
    assert!(f
        .service
        .environment
        .claude_root
        .join("jajan/SKILL.md")
        .exists());
    assert_eq!(f.config().skills["jajan"].placements.len(), 2);
}
#[test]
fn corrupt_state_and_unowned_off_fail_without_deleting_user_data() {
    let f = Fixture::new();
    f.agent("codex");
    f.service.set("jajan", true).unwrap();
    fs::remove_file(f.installed("jajan").join(".jajan-managed")).unwrap();
    assert!(f.service.set("jajan", false).is_err());
    assert!(f.config().skills["jajan"].enabled);
    let before = fs::read(f.installed("jajan").join("SKILL.md")).unwrap();
    fs::write(f.service.root.join("settings.json"), b"bad config").unwrap();
    assert!(f.service.list().is_err());
    assert_eq!(
        fs::read(f.installed("jajan").join("SKILL.md")).unwrap(),
        before
    );
    assert_eq!(
        fs::read(f.service.root.join("settings.json")).unwrap(),
        b"bad config"
    );
}
#[test]
fn state_write_failure_rolls_back_every_agent_copy() {
    let f = Fixture::new();
    f.agent("codex");
    f.agent("claude");
    f.service.set("jajan", true).unwrap();
    let before = f.config();
    let mut after = before.clone();
    after.skills.get_mut("jajan").unwrap().revision = "new".into();
    let state = f.service.root.join("settings.json");
    fs::remove_file(&state).unwrap();
    fs::create_dir(&state).unwrap();
    let dests = &before.skills["jajan"].placements;
    for p in dests {
        fs::write(p.join("SKILL.md"), "keep my edits").unwrap();
    }
    let changes: Vec<_> = dests
        .iter()
        .map(|p| (p.clone(), Some("new bundle")))
        .collect();
    assert!(installer::transact(&f.service.root, &before, &after, &changes).is_err());
    for p in dests {
        assert_eq!(
            fs::read_to_string(p.join("SKILL.md")).unwrap(),
            "keep my edits"
        );
    }
    assert!(!f.service.root.join("transaction.json").exists());
}
#[cfg(unix)]
#[test]
fn on_replaces_symlink_entry_without_modifying_its_shared_source() {
    let f = Fixture::new();
    f.agent("codex");
    let source = f._tempdir.path().join("shared-skill");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("SKILL.md"), "shared original").unwrap();
    let dest = f.installed("jajan");
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&source, &dest).unwrap();
    f.service.set("jajan", true).unwrap();
    assert!(!fs::symlink_metadata(&dest)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(
        fs::read_to_string(source.join("SKILL.md")).unwrap(),
        "shared original"
    );
    f.service.set("jajan", false).unwrap();
    assert_eq!(
        fs::read_to_string(source.join("SKILL.md")).unwrap(),
        "shared original"
    );
}
#[test]
fn cross_instance_lock_refuses_parallel_changes() {
    let f = Fixture::new();
    fs::create_dir_all(&f.service.root).unwrap();
    let mut lock = fs::File::create(f.service.root.join("settings.lock")).unwrap();
    lock.write_all(b"").unwrap();
    lock.lock_exclusive().unwrap();
    assert!(f.service.list().is_err());
}
#[test]
fn catalog_is_real_self_contained_resources_and_does_not_ship_example_capabilities() {
    for s in catalog() {
        assert_eq!(s.markdown.lines().next(), Some("---"));
        assert!(s.markdown.contains(&format!("name: {}", s.id)));
        assert!(!s.markdown.contains("TODO"));
        assert!(!s.markdown.contains("JAJAN_SKILLS_TEST_ROOT"));
    }
    assert!(catalog()[0].markdown.contains("워크플로우"));
}
