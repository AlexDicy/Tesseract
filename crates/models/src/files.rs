use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::Agent;
use ureq::http::StatusCode;

const ATTEMPTS: u32 = 5;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// A download that takes longer continues with a new connection.
const BODY_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("could not download {url}")]
    Request {
        url: String,
        #[source]
        source: Box<ureq::Error>,
    },
    #[error("could not write {path}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{url} is not the expected file")]
    WrongContent { url: String },
}

pub struct ModelFile {
    /// May start with a folder.
    pub name: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
}

impl ModelFile {
    /// Downloads the file if it is missing, and continues where an earlier download stopped.
    ///
    /// It only gets its name once its checksum is right.
    pub fn ensure(&self, directory: &Path) -> Result<PathBuf, DownloadError> {
        let path = directory.join(self.name);
        if path.exists() {
            return Ok(path);
        }
        let write_error = |source| DownloadError::Write { path: path.clone(), source };

        fs::create_dir_all(path.parent().unwrap_or(directory)).map_err(write_error)?;
        let partial_path = directory.join(format!("{}.part", self.name));
        let mut partial = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&partial_path)
            .map_err(write_error)?;
        // Another process may be downloading the same file.
        partial.lock().map_err(write_error)?;
        if path.exists() {
            return Ok(path);
        }

        self.download(&mut partial)?;
        if checksum(&mut partial).map_err(write_error)? != self.sha256 {
            fs::remove_file(&partial_path).map_err(write_error)?;
            return Err(DownloadError::WrongContent { url: self.url.to_owned() });
        }
        partial.sync_all().map_err(write_error)?;
        fs::rename(&partial_path, &path).map_err(write_error)?;
        Ok(path)
    }

    fn download(&self, partial: &mut File) -> Result<(), DownloadError> {
        let agent = Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_recv_response(Some(CONNECT_TIMEOUT))
            .timeout_recv_body(Some(BODY_TIMEOUT))
            .build()
            .new_agent();
        let mut attempt = 1;
        loop {
            match self.continue_download(&agent, partial) {
                Ok(()) => return Ok(()),
                Err(source) if attempt == ATTEMPTS => {
                    let source = Box::new(source);
                    return Err(DownloadError::Request { url: self.url.to_owned(), source });
                }
                Err(_) => sleep(Duration::from_secs(1 << attempt)),
            }
            attempt += 1;
        }
    }

    fn continue_download(&self, agent: &Agent, partial: &mut File) -> Result<(), ureq::Error> {
        let start = partial.metadata()?.len();
        let mut request = agent.get(self.url);
        if start > 0 {
            request = request.header("Range", format!("bytes={start}-"));
        }
        let response = match request.call() {
            // Nothing is left to download.
            Err(ureq::Error::StatusCode(416)) => return Ok(()),
            response => response?,
        };
        if response.status() != StatusCode::PARTIAL_CONTENT {
            partial.set_len(0)?;
        }
        io::copy(&mut response.into_body().into_reader(), partial)?;
        Ok(())
    }
}

fn checksum(file: &mut File) -> io::Result<String> {
    file.rewind()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let length = file.read(&mut buffer)?;
        if length == 0 {
            break;
        }
        hasher.update(&buffer[..length]);
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    /// Sends half of the content and hangs up, then answers a request for the rest.
    fn serve_with_interruption(listener: TcpListener) {
        let answer = |expected_range: Option<&str>, response: &str| {
            let (mut connection, _) = listener.accept().unwrap();
            let headers: Vec<String> = BufReader::new(&connection)
                .lines()
                .map(|line| line.unwrap().to_lowercase())
                .take_while(|line| !line.is_empty())
                .collect();
            let range = headers.iter().find_map(|header| header.strip_prefix("range: "));
            assert_eq!(range, expected_range);
            connection.write_all(response.as_bytes()).unwrap();
        };
        answer(None, "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nhello");
        answer(
            Some("bytes=5-"),
            "HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 5-9/10\r\n\r\nworld",
        );
    }

    #[test]
    fn continues_an_interrupted_download() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let server = thread::spawn(|| serve_with_interruption(listener));
        let file = ModelFile {
            name: "greeting",
            url: url.leak(),
            sha256: "936a185caaa266bb9cbe981e9e05cb78cd732b0b3280eb944412bb6f8f8f07af",
        };

        let directory = tempfile::tempdir().unwrap();
        let path = file.ensure(directory.path()).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "helloworld");
        server.join().unwrap();
    }
}
