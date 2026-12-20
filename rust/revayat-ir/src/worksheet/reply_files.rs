use crate::{IrError, ir, replies::restamp};
use std::{fs, path::PathBuf};

struct ReplyFile {
    path: PathBuf,
    raw: String,
    stamped: Option<String>,
}

impl ReplyFile {
    fn verify(&self) -> Result<(), IrError> {
        if fs::read(&self.path)? != self.raw.as_bytes() {
            return Err(IrError::refused(
                "worksheet_changed",
                self.path.display().to_string(),
            ));
        }
        Ok(())
    }
}

/// Validate every selected input before committing, even when only the folder moves.
#[derive(Default)]
pub(super) struct ReplyFiles(Vec<ReplyFile>);

impl ReplyFiles {
    pub(super) fn queue(&mut self, path: PathBuf, raw: String, stamps: Option<(String, String)>) {
        let stamped = stamps
            .map(|(geometry, content)| restamp(&raw, &geometry, &content, &Default::default()));
        self.queue_stamped(path, raw, stamped);
    }

    pub(super) fn queue_stamped(&mut self, path: PathBuf, raw: String, stamped: Option<String>) {
        self.0.push(ReplyFile { path, raw, stamped });
    }

    pub(super) fn verify(&self) -> Result<(), IrError> {
        self.0.iter().try_for_each(ReplyFile::verify)
    }

    pub(super) fn write_headers(self) -> Result<(), IrError> {
        for file in self.0 {
            if let Some(stamped) = &file.stamped
                && stamped != &file.raw
            {
                file.verify()?;
                ir::write_text(file.path, stamped)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_to_a_read_only_input_blocks_the_whole_batch() -> Result<(), IrError> {
        let tmp = tempfile::tempdir()?;
        let first = tmp.path().join("p0001.done.txt");
        let second = tmp.path().join("p0002.done.txt");
        fs::write(&first, "first")?;
        fs::write(&second, "second")?;
        let mut files = ReplyFiles::default();
        files.queue(
            first.clone(),
            "first".into(),
            Some(("geometry".into(), "content".into())),
        );
        files.queue(second.clone(), "second".into(), None);
        fs::write(&second, "editor's revision")?;
        assert_eq!(files.verify().unwrap_err().code(), "worksheet_changed");
        assert_eq!(fs::read_to_string(first)?, "first");
        assert_eq!(fs::read_to_string(second)?, "editor's revision");
        Ok(())
    }
}
