use super::*;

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
