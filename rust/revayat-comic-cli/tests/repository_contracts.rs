use std::{collections::BTreeSet, fs, path::PathBuf, process::Command};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn tracked_text_and_packaged_skill_have_valid_utf8() {
    let repo = root();
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "repository hygiene requires a Git checkout"
    );
    let mut checked = 0;
    for name in output
        .stdout
        .split(|&byte| byte == 0)
        .filter(|name| !name.is_empty())
    {
        let name = std::str::from_utf8(name).expect("repository path must be UTF-8");
        let path = repo.join(name);
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        if matches!(
            extension,
            "rs" | "md"
                | "json"
                | "toml"
                | "lock"
                | "yml"
                | "yaml"
                | "txt"
                | "tsv"
                | "csv"
                | "ps1"
                | "sh"
                | "ts"
        ) || matches!(name, ".gitattributes" | ".gitignore" | ".editorconfig")
        {
            let bytes = fs::read(&path).unwrap();
            assert!(
                std::str::from_utf8(&bytes).is_ok(),
                "non-UTF-8 text file: {name}"
            );
            checked += 1;
        }
    }
    assert!(
        checked > 100,
        "did not inspect the complete source checkout"
    );
    let skill = fs::read_to_string(repo.join("skills/revayat-comic/SKILL.md")).unwrap();
    assert!(skill.starts_with("---\nname: revayat-comic\n"));
    let header = skill.split("\n---\n").next().unwrap();
    assert!(header.lines().any(|line| line.starts_with("description: ")));
    assert!(header.contains(concat!("\"version\":\"", env!("CARGO_PKG_VERSION"), "\"")));
    let files = fs::read_to_string(repo.join("install/skill-files.txt")).unwrap();
    let mut seen = BTreeSet::new();
    for file in files.lines() {
        assert!(seen.insert(file), "duplicate packaged skill path: {file}");
        assert!(
            !file.is_empty() && !file.starts_with('/') && !file.split('/').any(|part| part == "..")
        );
        assert!(
            repo.join("skills/revayat-comic").join(file).is_file(),
            "missing packaged skill file: {file}"
        );
    }
}

#[test]
fn readme_badges_and_plugin_versions_match_the_cli_release() {
    let repo = root();
    let version = env!("CARGO_PKG_VERSION");
    let workflows = "https://github.com/KiaroSama/Revayat-Comic-Skill/actions/workflows";
    let shields = "https://img.shields.io/";
    let github_repo = "KiaroSama/Revayat-Comic-Skill";
    for (path, size_anchor, tail) in [
        (
            "README.md",
            "#development",
            ["## Author", "## License", "## Donate"],
        ),
        (
            "README.fa.md",
            "#توسعه",
            ["## نویسنده", "## مجوز", "## حمایت مالی"],
        ),
    ] {
        let text = fs::read_to_string(repo.join(path)).unwrap();
        let archive = format!("revayat-comic-v{version}-linux-x64.zip");
        assert!(
            text.contains(&format!("-signature {archive}.sig {archive}")),
            "{path}"
        );
        let badges: Vec<_> = text
            .lines()
            .filter(|line| line.starts_with("[!["))
            .map(|line| line.split_once("](").unwrap().1.split_once(")](").unwrap())
            .map(|(image, target)| (image, target.strip_suffix(')').unwrap()))
            .collect();
        assert_eq!(badges.len(), 15, "{path}");
        for (index, workflow, filters) in [
            (0, "ci", "branch=main&label=CI"),
            (2, "gitleaks", "branch=main&event=push&label=Gitleaks"),
        ] {
            let (image, link) = badges[index];
            assert_eq!(link, format!("{workflows}/{workflow}.yml"), "{path}");
            assert!(image.starts_with(&format!(
                "{shields}github/actions/workflow/status/{github_repo}/{workflow}.yml?{filters}&style=flat-square&color="
            )), "{path}");
        }
        let (coverage, link) = badges[1];
        assert_eq!(link, format!("{workflows}/ci.yml"), "{path}");
        assert_eq!(
            coverage, "https://kiarosama.github.io/Revayat-Comic-Skill/coverage.svg",
            "{path}: use the live main coverage status"
        );
        assert_eq!(
            badges[3],
            (
                "https://img.shields.io/badge/license-GPL--3.0-2563eb?style=flat-square",
                "LICENSE"
            ),
            "{path}"
        );
        assert_eq!(
            badges[4],
            (
                format!("{shields}github/v/tag/{github_repo}?style=flat-square&color=ea580c")
                    .as_str(),
                "#releases-and-tags"
            ),
            "{path}"
        );
        assert_eq!(
            badges[5],
            (
                format!("{shields}github/v/release/{github_repo}?style=flat-square&color=dc2626")
                    .as_str(),
                "https://github.com/KiaroSama/Revayat-Comic-Skill/releases"
            ),
            "{path}"
        );
        assert_eq!(
            badges[10],
            (
                format!("{shields}github/repo-size/{github_repo}?style=flat-square&color=ca8a04")
                    .as_str(),
                size_anchor
            ),
            "{path}"
        );
        assert_eq!(
            badges[14],
            (
                "https://img.shields.io/badge/Support-donations-d04a9a?style=flat-square",
                "#donate"
            ),
            "{path}"
        );
        let colors: BTreeSet<_> = badges
            .iter()
            .map(|(image, _)| {
                if *image == coverage {
                    let workflow =
                        fs::read_to_string(repo.join(".github/workflows/ci.yml")).unwrap();
                    let job = workflow.split_once("  coverage-badge:").unwrap().1;
                    assert!(job.contains("cat > badge/coverage.svg"));
                    assert!(
                        job.contains("select(.context == \"coverage\" and .target_url == $url)")
                    );
                    assert!(job.contains("coverage: $percent"));
                    assert!(job.contains("path: badge"));
                    assert!(!job.contains("actions/checkout"));
                    assert!(job.contains("success) color=047857"));
                    return "047857";
                }
                let label = image.strip_prefix(shields).unwrap();
                let color = if label.starts_with("github/") {
                    label.split_once("style=flat-square&color=").unwrap().1
                } else {
                    let payload = label
                        .strip_prefix("badge/")
                        .unwrap()
                        .strip_suffix("?style=flat-square")
                        .unwrap();
                    payload.rsplit_once('-').unwrap().1
                };
                assert_eq!(color.len(), 6, "{path}: {image}");
                assert!(
                    color.bytes().all(|b| b.is_ascii_hexdigit()),
                    "{path}: {image}"
                );
                color
            })
            .collect();
        assert_eq!(colors.len(), badges.len(), "{path}: duplicate badge colors");
        let headings: Vec<_> = text
            .lines()
            .filter(|line| line.starts_with("## "))
            .collect();
        assert!(headings.ends_with(&tail), "{path}: README ending order");
    }
    for (path, pointer) in [
        ("plugin.json", "/version"),
        ("integrations/claude-desktop/manifest.json", "/version"),
        (".copilot-plugin/plugin.json", "/version"),
        (".devin-plugin/plugin.json", "/version"),
        (".kimi-plugin/plugin.json", "/version"),
        (".muse-plugin/plugin.json", "/version"),
        (".github/plugin/marketplace.json", "/plugins/0/version"),
        ("gemini-extension.json", "/version"),
        ("package.json", "/version"),
        (".claude-plugin/plugin.json", "/version"),
        (".claude-plugin/marketplace.json", "/plugins/0/version"),
        (".cursor-plugin/plugin.json", "/version"),
        (".codex-plugin/plugin.json", "/version"),
        (".antigravity-plugin/plugin.json", "/version"),
    ] {
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(repo.join(path)).unwrap()).unwrap();
        assert_eq!(
            manifest
                .pointer(pointer)
                .and_then(serde_json::Value::as_str),
            Some(version),
            "{path}"
        );
    }
}

#[test]
fn complete_workflow_fits_the_smallest_host_and_ships_its_procedures() {
    let repo = root();
    let skill = repo.join("skills/revayat-comic");
    let guide = fs::read_to_string(skill.join("SKILL.md")).unwrap();
    let inventory = fs::read_to_string(repo.join("install/skill-files.txt")).unwrap();
    let (_, body) = guide.split_once("\n---\n").unwrap();
    assert!(
        body.len() <= 24_000,
        "Antigravity truncates the {}-byte body",
        body.len()
    );
    assert!(body.contains("matches the version in this skill’s metadata"));
    let steps: Vec<_> = body
        .lines()
        .filter_map(|line| {
            line.strip_prefix("## Step ")?
                .split_once(':')?
                .0
                .parse::<u8>()
                .ok()
        })
        .collect();
    assert_eq!(steps, (1..=11).collect::<Vec<_>>());
    for (path, markers) in [
        (
            "references/worksheet-translation.md",
            ["## Step 5:", "### Batch work"],
        ),
        (
            "references/lettering-workflow.md",
            ["## Step 7:", "--verify-ledger"],
        ),
        ("references/delivery.md", ["## Step 11:", "qa package"]),
    ] {
        assert!(
            body.contains(&format!("]({path})")),
            "unlinked procedure: {path}"
        );
        assert!(
            inventory.lines().any(|item| item == path),
            "unpackaged procedure: {path}"
        );
        let procedure = fs::read_to_string(skill.join(path)).unwrap();
        assert!(
            markers.iter().all(|marker| procedure.contains(*marker)),
            "incomplete procedure: {path}"
        );
    }
}

#[test]
fn packaged_examples_keep_the_selected_chapter() -> std::io::Result<()> {
    let repo = root();
    let skill = repo.join("skills/revayat-comic");
    let files = fs::read_to_string(repo.join("install/skill-files.txt"))?;
    for path in files.lines().filter(|path| path.ends_with(".md")) {
        let text = fs::read_to_string(skill.join(path))?;
        // Unmodified upstream prose is reference material, not a Comic command example.
        if path.starts_with("references/voice/writing-skills/") {
            continue;
        }
        for line in text.lines() {
            for argument in line.split("--doc ").skip(1) {
                assert!(
                    argument.starts_with(r#""$WORK/comic.json""#),
                    "Use the selected chapter in {path}: {line}"
                );
            }
        }
        assert!(!text.contains("overview.png"), "{path}");
        assert!(!text.contains("sheet*.png"), "{path}");
    }
    Ok(())
}

#[test]
fn translation_guides_use_current_constraints_and_evidence() -> std::io::Result<()> {
    let refs = root().join("skills/revayat-comic/references");
    let voice = fs::read_to_string(refs.join("voice/index.md"))?;
    assert!(voice.contains("Persian digits by default"));
    let policy = fs::read_to_string(refs.join("translation-policy.md"))?;
    let lettering = fs::read_to_string(refs.join("lettering-workflow.md"))?;
    for mode in ["--digits latin", "--digits keep"] {
        for guide in [&voice, &policy, &lettering] {
            assert!(guide.contains(mode), "missing numeral option {mode}");
        }
    }
    assert!(!voice.contains("ASCII-digit"));
    let worksheet = fs::read_to_string(refs.join("worksheet-translation.md"))?;
    assert!(worksheet.contains("constraints.glossary"));
    assert!(worksheet.contains("budget.truncated"));
    assert!(!worksheet.contains("nearest-first"));
    let roles = fs::read_to_string(refs.join("multi-agent-workflow.md"))?;
    assert!(roles.contains("translation-log.md"));
    assert!(roles.contains("references/delivery.md"));
    assert!(!roles.contains("*.log.md"));
    Ok(())
}

#[test]
fn command_wrappers_follow_the_current_publication_and_recovery_contract() -> std::io::Result<()> {
    let repo = root();
    for folder in ["commands", "com.github.copilot/commands"] {
        for (name, required, obsolete) in [
            (
                "translate-comic.md",
                &[
                    "qa check --strict",
                    "qa review-pack --verify-ledger",
                    "qa package --package",
                    "meta.sfx_policy",
                ][..],
                &["RAQM", "artwork-modified", "sheet*.png"][..],
            ),
            (
                "revayat-comic-qa.md",
                &[
                    r#"qa check --doc "$DOC" --strict"#,
                    r#"qa package --doc "$DOC" --package "$PACKAGE""#,
                    "artwork-changed",
                    "artwork_pixels_changed",
                    "pages_expected",
                    "pages_found",
                    "findings",
                ][..],
                &["--file", "stats.states", "sfx-untranslated"][..],
            ),
            (
                "revayat-comic-resume.md",
                &[
                    "worksheet status",
                    "worksheet build --pages",
                    "worksheet merge --pages",
                    "references/recovery.md",
                ][..],
                &["worksheet reconcile", "stale_worksheets"][..],
            ),
        ] {
            let path = repo.join(folder).join(name);
            let wrapper = fs::read_to_string(&path)?;
            for marker in required {
                assert!(
                    wrapper.contains(marker),
                    "{} is missing current guidance: {marker}",
                    path.display()
                );
            }
            for marker in obsolete {
                assert!(
                    !wrapper.contains(marker),
                    "{} still has obsolete guidance: {marker}",
                    path.display()
                );
            }
        }
    }
    let guide = fs::read_to_string(repo.join("skills/revayat-comic/references/sound-effects.md"))?;
    assert!(guide.contains("`sfx_notes`"));
    for obsolete in [
        "annotation-unplaced",
        "sfx-untranslated",
        "inpaint_heavy_pages",
    ] {
        assert!(
            !guide.contains(obsolete),
            "obsolete sound-effect guidance: {obsolete}"
        );
    }
    Ok(())
}

#[test]
fn every_qa_registry_code_has_a_documented_recovery_action() {
    let guide = fs::read_to_string(root().join("skills/revayat-comic/SKILL.md")).unwrap();
    for codes in [
        revayat_vision::qa::CODES,
        revayat_io::package::CODES,
        revayat_ir::certify::CODES,
    ] {
        assert_eq!(
            codes.iter().copied().collect::<BTreeSet<_>>().len(),
            codes.len(),
            "duplicate QA identifier"
        );
        for code in codes {
            let marker = format!("| `{code}` |");
            let row = guide
                .lines()
                .find(|line| line.starts_with(&marker))
                .unwrap_or_else(|| panic!("undocumented QA code: {code}"));
            let cells = row.split('|').map(str::trim).collect::<Vec<_>>();
            assert!(
                cells.len() >= 5 && !cells[2].is_empty() && !cells[3].is_empty(),
                "QA code needs a meaning and recovery action: {code}"
            );
        }
    }
}

#[test]
fn loaders_share_the_portable_skill_without_extra_permissions() {
    let repo = root();
    let manifest = |path: &str| -> serde_json::Value {
        serde_json::from_slice(&fs::read(repo.join(path)).unwrap()).unwrap()
    };
    let skill = fs::read_to_string(repo.join("skills/revayat-comic/SKILL.md")).unwrap();
    let header = skill.split("\n---\n").next().unwrap();
    let metadata: serde_json::Value = serde_json::from_str(
        header
            .lines()
            .find_map(|s| s.strip_prefix("metadata: "))
            .unwrap(),
    )
    .unwrap();
    // Hermes rejects the entire skill if one metadata value is a map or a list.
    assert!(
        metadata
            .as_object()
            .unwrap()
            .values()
            .all(serde_json::Value::is_string)
    );
    assert!(header.contains("compatibility: ") && header.contains("revayat-comic"));
    assert!(!header.contains("allowed-tools:"));
    for file in [".kimi-plugin/plugin.json", ".copilot-plugin/plugin.json"] {
        assert_eq!(manifest(file)["skills"], "./skills/");
    }
    let muse = manifest(".muse-plugin/plugin.json");
    assert_eq!(
        muse["capabilities"]["skills"],
        serde_json::json!([
            {"id":"revayat-comic", "path":"skills/revayat-comic/SKILL.md"},
            {"id":"persian", "path":"skills/persian/SKILL.md"},
            {"id":"persian-writing", "path":"skills/persian-writing/SKILL.md"},
            {"id":"avoid-ai-writing", "path":"skills/avoid-ai-writing/SKILL.md"},
            {"id":"ux-writing", "path":"skills/ux-writing/SKILL.md"}
        ])
    );
    assert_eq!(muse["capabilities"]["hooks"], serde_json::json!([]));
    let package = manifest("package.json");
    assert_eq!(package["pi"]["skills"], serde_json::json!(["./skills"]));
    assert!(package.get("scripts").is_none());
    assert!(repo.join(package["main"].as_str().unwrap()).is_file());
    assert_eq!(package["main"], package["exports"]["."]);
    for name in [
        "translate-comic",
        "revayat-comic-resume",
        "revayat-comic-qa",
    ] {
        let command = repo.join(format!("com.github.copilot/commands/{name}.md"));
        let body = fs::read_to_string(command).unwrap();
        assert!(body.contains("revayat-comic") && body.contains("$ARGUMENTS"));
    }
}
