use std::fs;
use std::io;
use std::path::Path;

use tempfile::{NamedTempFile, TempPath};

use super::EvalError;

const PENDING: &str = ".revayat-eval-pending";

pub(super) fn check_target(path: &Path, source: Option<&Path>) -> Result<bool, EvalError> {
    let _metadata = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && !crate::install::linked(&meta) => meta,
        Ok(_) => {
            return Err(EvalError::Invalid(
                "evaluation output must be a regular file",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    if let Some(source) = source {
        let actual = path.canonicalize()?;
        #[cfg(windows)]
        let same = actual.as_os_str().eq_ignore_ascii_case(source.as_os_str());
        #[cfg(not(windows))]
        let same = actual == source;
        #[cfg(unix)]
        let same = {
            use std::os::unix::fs::MetadataExt;
            let input = source.metadata()?;
            same || (_metadata.dev(), _metadata.ino()) == (input.dev(), input.ino())
        };
        if same {
            return Err(EvalError::Invalid(
                "evaluation output would replace the case input",
            ));
        }
    }
    Ok(true)
}

pub(super) fn with_claim<T>(
    out: &Path,
    write: impl FnOnce(&Path) -> Result<T, EvalError>,
) -> Result<T, EvalError> {
    let pending = out.join(PENDING);
    fs::create_dir(&pending).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            EvalError::Invalid("evaluation output is in use or has an interrupted publication")
        } else {
            error.into()
        }
    })?;
    let result = write(&pending);
    if result.is_ok() {
        fs::remove_dir(&pending)?;
    } else if !matches!(result, Err(EvalError::Rollback { .. })) {
        let _ = fs::remove_dir(&pending);
    }
    result
}

pub(super) fn publish_pair(
    pending: &Path,
    source: Option<&Path>,
    targets: [&Path; 2],
    files: [NamedTempFile; 2],
) -> Result<(), EvalError> {
    publish(pending, source, targets, files, |file, target| {
        file.persist_noclobber(target).map_err(|e| e.error)?;
        Ok(())
    })
}

fn publish(
    pending: &Path,
    source: Option<&Path>,
    targets: [&Path; 2],
    files: [NamedTempFile; 2],
    promote: impl Fn(NamedTempFile, &Path) -> io::Result<()>,
) -> Result<(), EvalError> {
    let backups = targets.map(|target| pending.join(target.file_name().expect("named output")));
    let mut saved = [false; 2];
    let mut promoted = [None, None];
    let result = (|| -> Result<(), EvalError> {
        for (i, (file, target)) in files.into_iter().zip(targets).enumerate() {
            file.as_file().sync_all()?;
            let generation = crate::install::digest(file.path())
                .map_err(io::Error::other)?
                .ok_or_else(|| io::Error::other("staged evaluation output disappeared"))?;
            if check_target(target, source)? {
                fs::rename(target, &backups[i])?;
                saved[i] = true;
            }
            promote(file, target)?;
            promoted[i] = Some(generation);
        }
        Ok(())
    })();
    if let Err(cause) = result {
        let rollback = (|| -> io::Result<()> {
            for (i, target) in targets.into_iter().enumerate().rev() {
                if let Some(expected) = promoted[i].as_ref() {
                    if crate::install::digest(target)
                        .map_err(io::Error::other)?
                        .as_ref()
                        != Some(expected)
                    {
                        return Err(io::Error::other(
                            "published evaluation output changed during rollback",
                        ));
                    }
                    fs::remove_file(target)?;
                }
                if saved[i] {
                    let mut backup = TempPath::try_from_path(&backups[i])?;
                    backup.disable_cleanup(true);
                    backup
                        .persist_noclobber(target)
                        .map_err(|error| error.error)?;
                }
            }
            Ok(())
        })();
        return match rollback {
            Ok(()) => Err(cause),
            Err(rollback) => Err(EvalError::Rollback {
                cause: Box::new(cause),
                rollback,
                pending: pending.to_owned(),
            }),
        };
    }
    for (saved, path) in saved.into_iter().zip(backups) {
        if saved {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn eval_pair_contract_refuses_a_concurrent_build() -> Result<(), EvalError> {
        let root = tempfile::tempdir_in(std::env::current_dir()?)?;
        let source = root.path().join("cases.json");
        fs::write(
            &source,
            r#"{"cases":[{"id":"sample","source":"source","language":"en","balloon":[0.4,0.2]}]}"#,
        )?;
        let wait = Duration::from_secs(5);
        let (claimed, waiting) = mpsc::channel();
        let (release, released) = mpsc::channel();
        std::thread::scope(|scope| -> Result<(), EvalError> {
            let first = scope.spawn(|| {
                with_claim(root.path(), move |_| {
                    claimed.send(()).map_err(io::Error::other)?;
                    released.recv_timeout(wait).map_err(io::Error::other)?;
                    Ok(())
                })
            });
            waiting.recv_timeout(wait).map_err(io::Error::other)?;
            assert!(matches!(
                super::super::build_pages(Some(&source), root.path()),
                Err(EvalError::Invalid(
                    "evaluation output is in use or has an interrupted publication"
                ))
            ));
            assert!(!root.path().join("sample.png").exists());
            release.send(()).map_err(io::Error::other)?;
            first
                .join()
                .map_err(|_| io::Error::other("claim holder panicked"))??;
            Ok(())
        })
    }

    #[test]
    fn eval_pair_contract_rolls_back_failed_task_promotion() -> Result<(), EvalError> {
        let root = tempfile::tempdir_in(std::env::current_dir()?)?;
        let pending = root.path().join(PENDING);
        fs::create_dir(&pending)?;
        let page = root.path().join("case.png");
        let task = root.path().join("case.input.json");
        let targets = [page.as_path(), task.as_path()];
        for replace in [false, true] {
            if replace {
                fs::write(&page, "old page")?;
                fs::write(&task, "old task")?;
            }
            let mut files = [
                NamedTempFile::new_in(&pending)?,
                NamedTempFile::new_in(&pending)?,
            ];
            for file in &mut files {
                file.write_all(b"new generation")?;
            }
            let outcome = publish(&pending, None, targets, files, |file, target| {
                if target == task {
                    return Err(io::Error::other("injected task promotion failure"));
                }
                file.persist_noclobber(target).map_err(|e| e.error)?;
                Ok(())
            });
            assert!(matches!(outcome, Err(EvalError::Io(_))));
            if replace {
                assert_eq!(fs::read(&page)?, b"old page");
                assert_eq!(fs::read(&task)?, b"old task");
            } else {
                assert!(!page.exists());
                assert!(!task.exists());
            }
            assert!(fs::read_dir(&pending)?.next().is_none());
        }
        Ok(())
    }
}
