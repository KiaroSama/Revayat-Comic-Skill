//! Host names may share a physical skill directory. Keep each journal target unique.
use std::path::{Path, PathBuf};

const COMMON: &[(&str, &str)] = &[
    ("claude", ".claude"),
    ("kiro", ".kiro"),
    ("codex", ".codex"),
    ("cursor", ".cursor"),
    ("cline", ".cline"),
    ("hermes", ".hermes"),
    ("antigravity", ".agents"),
    ("gemini", ".gemini"),
    ("vibe", ".vibe"),
    ("kimi", ".kimi-code"),
    ("trae", ".trae"),
    ("grok", ".grok"),
    ("droid", ".factory"),
    ("qwen", ".qwen"),
];

pub(super) fn targets(user: bool) -> Vec<(&'static str, PathBuf)> {
    let mut roots = COMMON.to_vec();
    if user {
        roots.extend([
            ("opencode", ".config/opencode"),
            ("copilot", ".copilot"),
            ("pi", ".pi/agent"),
            ("openclaw", ".openclaw"),
            ("nanobot", ".nanobot/workspace"),
        ]);
    } else {
        roots.extend([
            ("opencode", ".opencode"),
            ("copilot", ".github"),
            ("pi", ".pi"),
            ("openclaw", ""),
        ]);
    }
    roots
        .into_iter()
        .map(|(name, root)| (name, PathBuf::from(root)))
        .collect()
}

pub(super) fn canonical(agent: &str, user: bool) -> &str {
    match agent {
        "vscode" => "copilot",
        "devin" | "muse" => "antigravity",
        "nanobot" if !user => "antigravity",
        _ => agent,
    }
}

pub(super) fn discover(base: &Path, root: &Path) -> bool {
    // Project roots and .github are common even without these agents.
    if root.as_os_str().is_empty() {
        return false;
    }
    if root == Path::new(".github") {
        return base.join(root).join("skills").is_dir();
    }
    base.join(root).is_dir()
}
