//! Fetches models, checks them, and removes them again.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::catalog::{self, Model};
use super::model::Progress;
use super::{Ai, Task};
use crate::core::error::{AppError, AppResult};

/// The file comes in parts of this size, so a connection that hangs is noticed.
const PART: u64 = 32 << 20;
const PART_TIMEOUT: Duration = Duration::from_secs(300);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

impl Ai {
    /// Downloads a model and continues where its last download ended. Returns false if it was
    /// stopped.
    pub fn download(&self, id: &str, on_progress: impl Fn(Progress)) -> AppResult<bool> {
        let model = catalog::find(id)?;
        self.run(|task| self.fetch(model, task, on_progress))
    }

    /// Deletes a model, also if only a part of it is there.
    pub fn remove(&self, id: &str) -> AppResult<()> {
        let model = catalog::find(id)?;
        self.run(|_| {
            for path in [self.path(model), self.partial_path(model)] {
                match fs::remove_file(path) {
                    Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
                    _ => {}
                }
            }
            Ok(())
        })
    }

    pub(super) fn path(&self, model: &Model) -> PathBuf {
        self.folder.join(model.file)
    }

    pub(super) fn partial_path(&self, model: &Model) -> PathBuf {
        self.folder.join(format!("{}.part", model.file))
    }

    fn fetch(&self, model: &Model, task: &Task, on_progress: impl Fn(Progress)) -> AppResult<bool> {
        fs::create_dir_all(&self.folder)?;
        let path = self.partial_path(model);
        if size(&path) > model.size {
            fs::remove_file(&path)?;
        }
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 1 << 20];
        let mut done = size(&path);
        if done > 0 {
            let mut existing = File::open(&path)?;
            loop {
                let count = existing.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                hash.update(&buffer[..count]);
            }
        }
        let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            )
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_global(Some(PART_TIMEOUT))
            .build()
            .into();
        on_progress(Progress { done, total: model.size });
        while done < model.size {
            let end = model.size.min(done + PART);
            let mut response = agent
                .get(model.url)
                .header("Range", format!("bytes={done}-{}", end - 1))
                .call()
                .map_err(offline)?;
            if response.status() != 206 {
                return Err(offline("the server did not send a part of the file"));
            }
            let mut body = response.body_mut().as_reader().take(end - done);
            while done < end {
                if task.is_stopped() {
                    return Ok(false);
                }
                let count = body.read(&mut buffer).map_err(offline)?;
                if count == 0 {
                    return Err(offline("the connection was closed"));
                }
                file.write_all(&buffer[..count])?;
                hash.update(&buffer[..count]);
                done += count as u64;
                on_progress(Progress { done, total: model.size });
            }
        }
        file.sync_all()?;
        drop(file);
        let checksum: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        if checksum != model.checksum {
            fs::remove_file(&path)?;
            return Err(AppError::Internal(
                "The downloaded AI model is not the expected file, so it was deleted.".into(),
            ));
        }
        fs::rename(&path, self.path(model))?;
        Ok(true)
    }
}

pub(super) fn size(path: &std::path::Path) -> u64 {
    fs::metadata(path).map_or(0, |file| file.len())
}

fn offline(error: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!(
        "The AI model could not be downloaded: {error}. The next try continues from here."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    /// Serves parts of a file, and returns its address.
    fn serve(content: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let head: Vec<_> =
                    lines.map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
                let range = head
                    .iter()
                    .find_map(|line| {
                        line.to_lowercase().strip_prefix("range: bytes=").map(String::from)
                    })
                    .unwrap();
                let (start, end) = range.split_once('-').unwrap();
                let part = &content[start.parse().unwrap()..=end.parse().unwrap()];
                write!(
                    stream,
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    part.len()
                )
                .unwrap();
                let _ = stream.write_all(part);
            }
        });
        url
    }

    #[test]
    fn downloads_checks_and_continues() {
        let folder = tempfile::tempdir().unwrap();
        let ai = Ai::new(folder.path().join("models"));
        // Two parts, with a rest in the second one.
        let content: Vec<u8> = (0..PART + 1000).map(|index| (index % 251) as u8).collect();
        let checksum: String =
            Sha256::digest(&content).iter().map(|byte| format!("{byte:02x}")).collect();
        let url = serve(content.clone());
        let model = Model {
            file: "model",
            url: &url,
            size: content.len() as u64,
            checksum: &checksum,
            ..catalog::MODELS[0]
        };

        let task = Task::default();
        let stop_early = |progress: Progress| {
            if progress.done > 0 {
                task.stop();
            }
        };
        assert!(!ai.fetch(&model, &task, stop_early).unwrap());
        let before = size(&ai.partial_path(&model));
        assert!(before > 0 && before < model.size);
        assert!(!ai.path(&model).exists());

        let first = std::cell::Cell::new(None);
        let note = |progress: Progress| {
            if first.get().is_none() {
                first.set(Some(progress.done));
            }
        };
        assert!(ai.fetch(&model, &Task::default(), note).unwrap());
        assert_eq!(first.get(), Some(before));
        assert!(fs::read(ai.path(&model)).unwrap() == content);
        assert!(!ai.partial_path(&model).exists());

        let other = Model { file: "other", checksum: "00", ..model };
        assert!(ai.fetch(&other, &Task::default(), |_| {}).is_err());
        assert!(!ai.path(&other).exists() && !ai.partial_path(&other).exists());
    }
}
