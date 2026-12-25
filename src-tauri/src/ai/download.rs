//! Fetches the model once, checks it, and removes it again.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::model::{ModelStatus, Progress};
use super::{Ai, Task};
use crate::core::error::{AppError, AppResult};

struct Source<'a> {
    name: &'a str,
    file: &'a str,
    url: &'a str,
    size: u64,
    /// SHA-256 of the file. Another one is never used, wherever it came from.
    checksum: &'a str,
}

const QWEN: Source<'static> = Source {
    name: "Qwen3.5-4B",
    file: "Qwen3.5-4B-Q4_K_M.gguf",
    url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf",
    size: 2_740_937_888,
    checksum: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
};

const GIB: u64 = 1 << 30;
/// Measured while the model was running.
const NEEDED_MEMORY: u64 = 5 * GIB;
/// The system, a browser and Fidashy itself need the rest. Computers report a bit less memory than
/// they are sold with.
const COMFORTABLE_MEMORY: u64 = 11 * GIB;

/// The file comes in parts of this size, so a connection that hangs is noticed.
const PART: u64 = 32 << 20;
const PART_TIMEOUT: Duration = Duration::from_secs(300);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

impl Ai {
    pub fn status(&self) -> ModelStatus {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        let memory = system.total_memory();
        ModelStatus {
            name: QWEN.name.into(),
            is_installed: self.path(&QWEN).exists(),
            size: QWEN.size,
            downloaded: size(&self.partial_path(&QWEN)),
            needed_memory: NEEDED_MEMORY,
            memory,
            has_enough_memory: memory >= COMFORTABLE_MEMORY,
        }
    }

    /// The path of the model, if it was downloaded.
    pub fn installed(&self) -> AppResult<PathBuf> {
        let path = self.path(&QWEN);
        if path.exists() {
            Ok(path)
        } else {
            Err(AppError::invalid("Download the AI model first."))
        }
    }

    /// Downloads the model and continues where the last download ended. Returns false if it was
    /// stopped.
    pub fn download(&self, on_progress: impl Fn(Progress)) -> AppResult<bool> {
        self.run(|task| self.fetch(&QWEN, task, on_progress))
    }

    /// Deletes the model, also if only a part of it is there.
    pub fn remove(&self) -> AppResult<()> {
        self.run(|_| {
            for path in [self.path(&QWEN), self.partial_path(&QWEN)] {
                match fs::remove_file(path) {
                    Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
                    _ => {}
                }
            }
            Ok(())
        })
    }

    fn path(&self, source: &Source) -> PathBuf {
        self.folder.join(source.file)
    }

    fn partial_path(&self, source: &Source) -> PathBuf {
        self.folder.join(format!("{}.part", source.file))
    }

    fn fetch(
        &self,
        source: &Source,
        task: &Task,
        on_progress: impl Fn(Progress),
    ) -> AppResult<bool> {
        fs::create_dir_all(&self.folder)?;
        let path = self.partial_path(source);
        if size(&path) > source.size {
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
        on_progress(Progress { done, total: source.size });
        while done < source.size {
            let end = source.size.min(done + PART);
            let mut response = agent
                .get(source.url)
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
                on_progress(Progress { done, total: source.size });
            }
        }
        file.sync_all()?;
        drop(file);
        let checksum: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        if checksum != source.checksum {
            fs::remove_file(&path)?;
            return Err(AppError::Internal(
                "The downloaded AI model is not the expected file, so it was deleted.".into(),
            ));
        }
        fs::rename(&path, self.path(source))?;
        Ok(true)
    }
}

fn size(path: &std::path::Path) -> u64 {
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
        let source = Source {
            name: "",
            file: "model",
            url: &url,
            size: content.len() as u64,
            checksum: &checksum,
        };

        let task = Task::default();
        let stop_early = |progress: Progress| {
            if progress.done > 0 {
                task.stop();
            }
        };
        assert!(!ai.fetch(&source, &task, stop_early).unwrap());
        let before = size(&ai.partial_path(&source));
        assert!(before > 0 && before < source.size);
        assert!(!ai.path(&source).exists());

        let first = std::cell::Cell::new(None);
        let note = |progress: Progress| {
            if first.get().is_none() {
                first.set(Some(progress.done));
            }
        };
        assert!(ai.fetch(&source, &Task::default(), note).unwrap());
        assert_eq!(first.get(), Some(before));
        assert!(fs::read(ai.path(&source)).unwrap() == content);
        assert!(!ai.partial_path(&source).exists());

        let other = Source { file: "other", checksum: "00", ..source };
        assert!(ai.fetch(&other, &Task::default(), |_| {}).is_err());
        assert!(!ai.path(&other).exists() && !ai.partial_path(&other).exists());
    }
}
