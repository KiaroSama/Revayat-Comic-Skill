use super::{StageError, failed, usage};
use crate::{Failure, InputSource, read_input};
use revayat_ir::{ir, workspace};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) struct Input {
    requested: PathBuf,
    resolved: PathBuf,
    claim: Option<workspace::Claim>,
    pub text: String,
}

fn read(path: &Path) -> Result<String, StageError> {
    read_input(fs::File::open(path)?, InputSource::VoiceFile).map_err(|error| match error {
        Failure::Usage(message) => usage(message),
        Failure::Runtime(message) => failed(message),
    })
}

impl Input {
    pub fn open(path: &Path, fix: bool) -> Result<Self, StageError> {
        let resolved = fs::canonicalize(path)?;
        let claim = fix
            .then(|| workspace::destination_claim(&resolved, &resolved))
            .transpose()
            .map_err(failed)?;
        let text = read(&resolved)?;
        Ok(Self {
            requested: path.to_owned(),
            resolved,
            claim,
            text,
        })
    }

    pub fn replace(&self, fixed: &str) -> Result<(), StageError> {
        // The claim serializes cooperating writers. External editors can still race the final rename.
        if !self.claim.as_ref().is_some_and(workspace::Claim::owns)
            || fs::canonicalize(&self.requested)? != self.resolved
            || read(&self.resolved)? != self.text
        {
            return Err(failed(
                "input file changed while linting, re-read it before applying fixes",
            ));
        }
        ir::write_text(&self.resolved, fixed).map_err(failed)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_intervening_editor_save() {
        let root = std::env::temp_dir().join(format!("voice-race-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("text.txt");
        fs::write(&path, "a".repeat(1 << 20)).unwrap();
        let input = Input::open(&path, true).unwrap();
        fs::write(&path, "newer").unwrap();
        assert!(input.replace("old").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"newer");
        drop(input);
        #[cfg(unix)]
        {
            let link = root.join("linked.txt");
            let other = root.join("other.txt");
            fs::write(&other, "newer").unwrap();
            std::os::unix::fs::symlink(&path, &link).unwrap();
            let input = Input::open(&link, true).unwrap();
            fs::remove_file(&link).unwrap();
            std::os::unix::fs::symlink(&other, &link).unwrap();
            assert!(input.replace("old").is_err());
            assert_eq!(fs::read(&other).unwrap(), b"newer");
            fs::remove_file(link).unwrap();
            fs::remove_file(other).unwrap();
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
