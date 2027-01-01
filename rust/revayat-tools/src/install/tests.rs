use super::*;

#[test]
fn manifest_entry_contract() -> Result<()> {
    let root = tempfile::tempdir_in(std::env::current_dir()?)?;
    let repo = root.path().join("source");
    let inventory = repo.join("install/skill-files.txt");
    let skill = repo.join("skills/revayat-comic");
    fs::create_dir_all(inventory.parent().unwrap())?;
    fs::create_dir_all(&skill)?;
    fs::write(skill.join("reference.md"), "reference")?;
    for force in [false, true] {
        let base = root.path().join(if force { "existing" } else { "fresh" });
        fs::create_dir(&base)?;
        let pointer_file = base.join("AGENTS.md");
        let installed = base.join(".agents/skills/revayat-comic/SKILL.md");
        fs::write(&pointer_file, "owner text\n")?;
        fs::write(&inventory, "SKILL.md\n")?;
        fs::write(skill.join("SKILL.md"), "valid skill")?;
        if force {
            safe_install(&repo, &base, "antigravity", false, false)?;
        }
        let old_pointer = fs::read(&pointer_file)?;
        let old_skill = digest(&installed)?;
        fs::write(skill.join("SKILL.md"), "")?;
        for invalid in ["reference.md\n", "skill.md\n", "SKILL.md\n"] {
            fs::write(&inventory, invalid)?;
            assert!(safe_install(&repo, &base, "antigravity", force, false).is_err());
            assert_eq!(fs::read(&pointer_file)?, old_pointer);
            assert_eq!(digest(&installed)?, old_skill);
            assert!(safe_install(&repo, &base, "antigravity", force, true)?.is_empty());
        }
        fs::write(skill.join("SKILL.md"), "updated skill")?;
        safe_install(&repo, &base, "antigravity", force, false)?;
        assert_eq!(fs::read_to_string(installed)?, "updated skill");
    }
    Ok(())
}

#[test]
fn bounded_installer_read_refuses_nonregular_objects() -> Result<()> {
    let root = tempfile::tempdir_in(std::env::current_dir()?)?;
    assert!(matches!(
        read_bounded(root.path()),
        Err(InstallError::UnsafePath(path)) if path == root.path()
    ));
    let regular = root.path().join("inventory");
    fs::write(&regular, b"SKILL.md\n")?;
    assert_eq!(read_bounded(&regular)?, b"SKILL.md\n");
    Ok(())
}

#[cfg(unix)]
#[test]
fn bounded_installer_read_refuses_fifo_without_writer() -> Result<()> {
    let root = tempfile::tempdir_in(std::env::current_dir()?)?;
    let fifo = root.path().join("inventory");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()?
            .success()
    );
    let (sender, receiver) = std::sync::mpsc::channel();
    let probe = fifo.clone();
    std::thread::spawn(move || {
        let _ = sender.send(read_bounded(&probe));
    });
    assert!(matches!(
        receiver.recv_timeout(std::time::Duration::from_secs(2)),
        Ok(Err(InstallError::UnsafePath(path))) if path == fifo
    ));
    Ok(())
}

#[test]
fn pointer_limit_contract() -> Result<()> {
    let root = tempfile::tempdir_in(std::env::current_dir()?)?;
    let base = unlinked_base(root.path())?;
    let repo = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    let target = base.join(".agents/skills/revayat-comic");
    let path = base.join("AGENTS.md");
    let prefix = "مالک\r\n";
    let overhead = pointer(prefix, std::slice::from_ref(&target))?.len();
    let at_limit = format!("{}{prefix}", "x".repeat(LIMIT as usize - overhead));
    fs::write(&path, &at_limit)?;
    safe_install(&repo, &base, "antigravity", false, false)?;
    let installed = digest(&target)?;
    assert_eq!(fs::metadata(&path)?.len(), LIMIT);
    safe_install(&repo, &base, "antigravity", true, false)?;
    assert_eq!(fs::metadata(&path)?.len(), LIMIT);
    let over = format!("x{at_limit}");
    fs::write(&path, &over)?;
    assert!(matches!(
        safe_install(&repo, &base, "antigravity", true, false),
        Err(InstallError::Invalid("generated AGENTS.md is too large"))
    ));
    assert_eq!(digest(&target)?, installed);
    assert_eq!(fs::read_to_string(&path)?, over);
    Ok(())
}

#[test]
fn pointer_paths_contract() -> Result<()> {
    #[cfg(windows)]
    let cases = [
        (r"\\?\C:\Project Space\مهارت", "C:/Project Space/مهارت"),
        (
            r"\\server\share\Project Space",
            "//server/share/Project Space",
        ),
        (
            r"\\?\UNC\server\share\Project Space",
            "//server/share/Project Space",
        ),
    ];
    #[cfg(not(windows))]
    let cases = [(r"/project/نام\skill", r"/project/نام\skill")];
    for (raw, expected) in cases {
        let destinations = [PathBuf::from(raw)];
        let rendered = pointer("Owner rules\r\n", &destinations)?;
        assert!(rendered.contains(&format!("{expected}/SKILL.md")));
        assert_eq!(pointer(&rendered, &destinations)?, rendered);
    }
    #[cfg(windows)]
    assert!(pointer("", &[PathBuf::from(r"\\.\CON")]).is_err());
    assert!(pointer("", &[PathBuf::from("bad\tpath")]).is_err());
    Ok(())
}

#[test]
fn installer_recovery_contract() -> Result<()> {
    enum State {
        BeforePointer,
        PartRestored,
        Committed,
        MissingBackup,
        CorruptBackup,
    }
    let root = tempfile::tempdir_in(std::env::current_dir()?)?;
    for (index, state) in [
        State::BeforePointer,
        State::PartRestored,
        State::Committed,
        State::MissingBackup,
        State::CorruptBackup,
    ]
    .into_iter()
    .enumerate()
    {
        let base = root.path().join(format!("case-{index}"));
        fs::create_dir(&base)?;
        let base = unlinked_base(&base)?;
        let tx = "tx-pointer";
        let control = base.join(CONTROL);
        let pending = control.join("pending.json");
        fs::create_dir_all(control.join(tx))?;
        let mut record = Record {
            tx: tx.into(),
            phase: if matches!(state, State::Committed) {
                Phase::Committed
            } else {
                Phase::Prepared
            },
            items: Vec::new(),
        };
        let skill = Path::new(".agents/skills/revayat-comic");
        fs::create_dir_all(base.join(skill))?;
        fs::write(base.join(skill).join("SKILL.md"), "old skill")?;
        fs::write(base.join("AGENTS.md"), "owner\r\nold pointer\r\n")?;
        let staged_skill = control.join(tx).join("stage-0");
        fs::create_dir(&staged_skill)?;
        fs::write(staged_skill.join("SKILL.md"), "new skill")?;
        fs::write(control.join(tx).join("stage-1"), "owner\r\nnew pointer\r\n")?;
        for (i, target) in [skill, Path::new("AGENTS.md")].into_iter().enumerate() {
            record.items.push(Item {
                target: target.into(),
                old: digest(&base.join(target))?,
                new: digest(&control.join(tx).join(format!("stage-{i}")))?.unwrap(),
            });
        }
        for i in 0..2 {
            let (target, stage, backup) = record.paths(&base, i)?;
            if i == 0 || !matches!(state, State::PartRestored) {
                rename(&target, &backup)?;
                if i == 0 || matches!(state, State::Committed) {
                    rename(&stage, &target)?;
                }
            }
            if i == 1 && matches!(state, State::MissingBackup) {
                fs::remove_file(&backup)?;
            } else if i == 1 && matches!(state, State::CorruptBackup) {
                fs::write(&backup, "unexpected generation")?;
            }
        }
        journal(&pending, &record, false)?;
        let refused = matches!(state, State::MissingBackup | State::CorruptBackup);
        for _ in 0..2 {
            let result = safe_install(&base, &base, "antigravity", true, true);
            if refused {
                assert!(matches!(result, Err(InstallError::Changed(_))));
                assert!(pending.is_file());
                let (target, _, _) = record.paths(&base, 0)?;
                assert_eq!(
                    digest(&target)?.as_deref(),
                    Some(record.items[0].new.as_str())
                );
            } else {
                assert!(result?.is_empty());
                for item in &record.items {
                    let expected = if matches!(state, State::Committed) {
                        Some(item.new.as_str())
                    } else {
                        item.old.as_deref()
                    };
                    assert_eq!(digest(&base.join(&item.target))?.as_deref(), expected);
                }
                assert!(fs::read_to_string(base.join("AGENTS.md"))?.starts_with("owner\r\n"));
                assert!(!pending.exists());
            }
        }
    }
    Ok(())
}

#[test]
fn resolves_install_scope() {
    let base = PathBuf::from("sandbox");
    let project = resolve_install_scope(Some(base.clone()), Some("project"), false);
    assert_eq!(project, Ok((base.clone(), false)));
    let user = resolve_install_scope(Some(base.clone()), Some("user"), false);
    assert_eq!(user, Ok((base.clone(), true)));
    let inferred = resolve_install_scope(None, Some("user"), false).ok();
    assert_eq!(inferred, std::env::home_dir().map(|path| (path, true)));
    assert!(resolve_install_scope(None, Some("project"), false).is_err());
    assert!(resolve_install_scope(Some(base), Some("project"), true).is_err());
}

#[test]
fn installs_from_explicit_repo_outside_working_directory() -> Result<()> {
    let target = tempfile::tempdir()?;
    let repo = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    let skill = repo.join("skills/revayat-comic/SKILL.md");
    let paths = safe_install(&repo, target.path(), "claude", false, false)?;
    assert_eq!(fs::read(paths[0].join("SKILL.md"))?, fs::read(skill)?);
    Ok(())
}

#[test]
fn recovery_restores_both_promoted_and_backed_up_destinations() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let base = unlinked_base(dir.path())?;
    let control = base.join(CONTROL);
    let tx = "tx-interrupted";
    let pending = control.join("pending.json");
    fs::create_dir_all(control.join(tx))?;
    let mut record = Record {
        tx: tx.into(),
        phase: Phase::Prepared,
        items: Vec::new(),
    };
    for (i, folder) in [".claude", ".cursor"].into_iter().enumerate() {
        let rel = Path::new(folder).join("skills/revayat-comic");
        let target = base.join(&rel);
        let stage = control.join(tx).join(format!("stage-{i}"));
        fs::create_dir_all(&target)?;
        fs::create_dir(&stage)?;
        fs::write(target.join("SKILL.md"), format!("old-{i}"))?;
        fs::write(stage.join("SKILL.md"), format!("new-{i}"))?;
        let old = digest(&target)?;
        let new = digest(&stage)?.ok_or(InstallError::Invalid("missing stage"))?;
        record.items.push(Item {
            target: rel,
            old,
            new,
        });
        let (target, stage, backup) = record.paths(&base, i)?;
        rename(&target, &backup)?;
        if i == 0 {
            rename(&stage, &target)?;
        }
    }
    journal(&pending, &record, false)?;
    assert!(matches!(
        safe_install(&base, &base, "all", true, false),
        Err(InstallError::Pending)
    ));
    safe_install(&base, &base, "all", true, true)?;
    for (i, item) in record.items.iter().enumerate() {
        assert_eq!(
            fs::read_to_string(base.join(&item.target).join("SKILL.md"))?,
            format!("old-{i}")
        );
    }
    assert!(!pending.exists());
    assert!(control.join(tx).join("rolled-back.json").is_file());
    Ok(())
}

#[test]
fn installs_only_requested_hosts_and_preserves_the_shared_pointer() -> Result<()> {
    let repo = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    for user_scope in [false, true] {
        let opencode = if user_scope {
            ".config/opencode"
        } else {
            ".opencode"
        };
        for (agent, blocker, selected) in [
            ("codex", opencode, ".codex"),
            ("all", ".agents", ".codex"),
            ("antigravity", opencode, ".agents"),
            ("opencode", ".agents", opencode),
        ] {
            let tmp = tempfile::tempdir()?;
            let base = tmp.path();
            let blocked = base.join(blocker);
            fs::create_dir_all(base.join(blocker).parent().unwrap_or(base))?;
            fs::write(&blocked, "local configuration")?;
            fs::create_dir_all(base.join(selected))?;
            let pointer = base.join("AGENTS.md");
            let owner = "Owner rules\r\n";
            fs::write(&pointer, owner)?;
            let installed = safe_install_scoped(&repo, base, agent, user_scope, false, false)?;
            assert_eq!(installed.len(), 1);
            assert!(installed[0].join("SKILL.md").is_file());
            assert_eq!(fs::read_to_string(&blocked)?, "local configuration");
            if selected == ".codex" {
                assert_eq!(fs::read_to_string(&pointer)?, owner);
                continue;
            }
            let guide = fs::read_to_string(&pointer)?;
            assert!(guide.starts_with(owner));
            assert!(guide.contains(&format!("{selected}/skills/revayat-comic/SKILL.md")));
            assert!(!guide.contains(&format!("{blocker}/skills/revayat-comic/SKILL.md")));

            let peer = if blocker == opencode {
                "opencode"
            } else {
                "antigravity"
            };
            assert!(safe_install_scoped(&repo, base, peer, user_scope, true, false).is_err());
            assert_eq!(fs::read_to_string(&pointer)?, guide);
            assert_eq!(fs::read_to_string(&blocked)?, "local configuration");
            fs::remove_file(&blocked)?;
            safe_install_scoped(&repo, base, peer, user_scope, false, false)?;
            let both = fs::read_to_string(&pointer)?;
            assert_eq!(both.matches(BEGIN).count(), 1);
            assert!(both.contains(&format!("{selected}/skills/revayat-comic/SKILL.md")));
            assert!(both.contains(&format!("{blocker}/skills/revayat-comic/SKILL.md")));
        }
    }
    Ok(())
}

#[test]
fn every_loader_receives_the_complete_skill_in_both_scopes() -> Result<()> {
    let repo = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    let (source, inventory) = manifest(&repo)?;
    let powershell = fs::read_to_string(repo.join("install/install.ps1"))?;
    let guide = fs::read_to_string(repo.join("install/README.md"))?;
    for (agent, project, user) in [
        ("claude", ".claude", ".claude"),
        ("codex", ".codex", ".codex"),
        ("cursor", ".cursor", ".cursor"),
        ("cline", ".cline", ".cline"),
        ("kiro", ".kiro", ".kiro"),
        ("hermes", ".hermes", ".hermes"),
        ("opencode", ".opencode", ".config/opencode"),
        ("antigravity", ".agents", ".agents"),
        ("copilot", ".github", ".copilot"),
        ("vscode", ".github", ".copilot"),
        ("gemini", ".gemini", ".gemini"),
        ("pi", ".pi", ".pi/agent"),
        ("openclaw", "", ".openclaw"),
        ("nanobot", ".agents", ".nanobot/workspace"),
        ("devin", ".agents", ".agents"),
        ("muse", ".agents", ".agents"),
        ("vibe", ".vibe", ".vibe"),
        ("kimi", ".kimi-code", ".kimi-code"),
        ("trae", ".trae", ".trae"),
        ("grok", ".grok", ".grok"),
        ("droid", ".factory", ".factory"),
        ("qwen", ".qwen", ".qwen"),
    ] {
        assert!(powershell.contains(&format!("'{agent}'")));
        assert!(guide.contains(&format!("`{agent}`")));
        for (user_scope, folder) in [(false, project), (true, user)] {
            let dir = Builder::new().prefix("کتاب مصور ").tempdir()?;
            let base = unlinked_base(dir.path())?;
            let chapter = base.join("فصل اول.txt");
            fs::write(&chapter, "Keep this chapter.")?;
            let paths = safe_install_scoped(&repo, &base, agent, user_scope, false, false)?;
            let target = base.join(folder).join("skills/revayat-comic");
            assert_eq!(
                paths.as_slice(),
                std::slice::from_ref(&target),
                "{agent}, user={user_scope}"
            );
            for (name, _) in &inventory {
                assert_eq!(fs::read(target.join(name))?, fs::read(source.join(name))?);
            }

            let entry = target.join("SKILL.md");
            fs::write(&entry, "Earlier local edits")?;
            let edited = digest(&target)?;
            let upgrade =
                |force| safe_install_scoped(&repo, &base, agent, user_scope, force, false);
            assert!(upgrade(false).is_err());
            assert_eq!(digest(&target)?, edited);
            assert_eq!(upgrade(true)?, paths);
            assert_eq!(fs::read(&entry)?, fs::read(source.join("SKILL.md"))?);
            let mut backups = Vec::new();
            for tx in fs::read_dir(base.join(CONTROL))? {
                let backup = tx?.path().join("backup-0");
                if backup.is_dir() {
                    backups.push(backup);
                }
            }
            assert_eq!(backups.len(), 1, "{agent}, user={user_scope}");
            assert_eq!(digest(&backups[0])?, edited);
            fs::rename(&target, base.join("upgrade"))?;
            fs::rename(&backups[0], &target)?;
            assert_eq!(digest(&target)?, edited);
            fs::rename(&target, base.join("removed"))?;
            assert!(!target.try_exists()?);
            assert_eq!(fs::read_to_string(&chapter)?, "Keep this chapter.");
        }
    }
    Ok(())
}

#[test]
fn shared_paths_are_selected_once_and_generic_roots_need_opt_in() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let base = unlinked_base(dir.path())?;
    let repo = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    for name in [".github", ".agents", "skills"] {
        fs::create_dir(base.join(name))?;
    }
    let paths = safe_install(&repo, &base, "all", false, false)?;
    assert_eq!(paths, [base.join(".agents/skills/revayat-comic")]);
    assert!(!base.join(".github/skills").exists());
    assert!(!base.join("skills/revayat-comic").exists());
    safe_install(&repo, &base, "copilot", false, false)?;
    assert!(safe_install(&repo, &base, "vscode", false, false).is_err());
    Ok(())
}

#[test]
fn updating_either_pointer_keeps_both_guides_and_the_owners_text() -> Result<()> {
    let repo = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    for user in [false, true] {
        let dir = tempfile::tempdir()?;
        let base = unlinked_base(dir.path())?;
        let pointer = base.join("AGENTS.md");
        fs::write(&pointer, "Keep this.\r\n")?;
        for agent in ["opencode", "antigravity"] {
            safe_install_scoped(&repo, &base, agent, user, false, false)?;
            assert!(safe_install_scoped(&repo, &base, agent, user, false, false).is_err());
        }
        for agent in ["opencode", "antigravity"] {
            safe_install_scoped(&repo, &base, agent, user, true, false)?;
            let text = fs::read_to_string(&pointer)?.replace('\\', "/");
            assert!(text.starts_with("Keep this.\r\n"));
            assert_eq!(text.matches(BEGIN).count(), 1);
            assert_eq!(text.matches(END).count(), 1);
            assert!(text.contains(".agents/skills/revayat-comic"));
            assert!(text.contains("opencode/skills/revayat-comic"));
        }
    }
    Ok(())
}
