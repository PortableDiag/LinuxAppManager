//! Short-lived GitHub response cache. Conditional requests alone do not save
//! anonymous rate-limit quota, so fresh responses are reused for five minutes.
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default, Serialize, Deserialize)]
struct Cached {
    body: String,
    etag: Option<String>,
    modified: Option<String>,
    checked: u64,
    #[serde(default)]
    retry_at: u64,
    #[serde(default)]
    error: Option<String>,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn fresh(c: &Cached, time: u64) -> bool {
    c.checked > 0 && time.saturating_sub(c.checked) < 300
}
type Locks = Mutex<HashMap<String, Arc<Mutex<()>>>>;
static LOCKS: OnceLock<Locks> = OnceLock::new();

pub fn get(url: &str, accept: &str) -> Result<String> {
    let token = crate::sources::github_token();
    // Credentials never appear on disk; isolate cached private results by token.
    let id = format!(
        "{:x}",
        Sha256::digest(format!(
            "{url}\n{accept}\n{}",
            token.as_deref().unwrap_or("")
        ))
    );
    let lock = LOCKS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(id.clone())
        .or_default()
        .clone();
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let dir = crate::config::cache_dir().join("http");
    let path = dir.join(&id);
    let mut cached: Cached = std::fs::read(&path)
        .ok()
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or_default();
    let time = now();
    if time < cached.retry_at {
        return Err(anyhow!(cached
            .error
            .clone()
            .unwrap_or_else(|| "GitHub request temporarily deferred".into())));
    }
    if fresh(&cached, time) {
        return Ok(cached.body);
    }
    let mut req = crate::sources::http_agent()
        .get(url)
        .set("User-Agent", "LinuxAppManager")
        .set("Accept", accept);
    if let Some(t) = token {
        req = req.set("Authorization", &format!("Bearer {t}"));
    }
    if let Some(e) = &cached.etag {
        req = req.set("If-None-Match", e);
    }
    if let Some(m) = &cached.modified {
        req = req.set("If-Modified-Since", m);
    }
    let result = match req.call() {
        Ok(resp) if resp.status() == 304 && cached.checked > 0 => {
            cached.checked = time;
            cached.error = None;
            cached.retry_at = 0;
            Ok(cached.body.clone())
        }
        Ok(resp) => {
            cached.etag = resp.header("ETag").map(str::to_owned);
            cached.modified = resp.header("Last-Modified").map(str::to_owned);
            cached.body = resp.into_string()?;
            cached.checked = time;
            cached.error = None;
            cached.retry_at = 0;
            Ok(cached.body.clone())
        }
        Err(ureq::Error::Status(status, resp)) => {
            let limited = status == 429
                || (status == 403
                    && (resp.header("X-RateLimit-Remaining") == Some("0")
                        || resp.header("Retry-After").is_some()));
            cached.retry_at = if limited {
                resp.header("X-RateLimit-Reset")
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or_else(|| {
                        time + resp
                            .header("Retry-After")
                            .and_then(|s| s.parse::<u64>().ok())
                            .unwrap_or(60)
                    })
                    .max(time + 1)
            } else {
                time + 60
            };
            let message = if limited {
                format!(
                    "GitHub rate limit reached; retry in {} seconds",
                    cached.retry_at.saturating_sub(time)
                )
            } else {
                format!("GitHub returned HTTP {status} for {url}")
            };
            cached.error = Some(message.clone());
            Err(anyhow!(message))
        }
        Err(e) => return Err(anyhow!("GitHub request failed: {e}")),
    };
    if std::fs::create_dir_all(&dir).is_ok() {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        let tmp = dir.join(format!("{id}.{}", std::process::id()));
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)
        {
            if serde_json::to_writer(&mut file, &cached).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reuse_window_is_bounded() {
        let c = Cached {
            checked: 100,
            ..Default::default()
        };
        assert!(fresh(&c, 399));
        assert!(!fresh(&c, 400));
        assert!(!fresh(&Cached::default(), 1));
    }
}

#[cfg(test)]
mod network_tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    #[test]
    fn cache_reuses_revalidates_and_reports_rate_limits() {
        if !crate::test_support::sandbox(
            "http_cache::network_tests::cache_reuses_revalidates_and_reports_rate_limits",
        ) {
            return;
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/test", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            for step in 0..3 {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut headers = String::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    headers.push_str(&line);
                }
                if step > 0 {
                    assert!(headers.to_lowercase().contains("if-none-match: \"one\""));
                }
                let response = match step {
                    0 => "HTTP/1.1 200 OK\r\nETag: \"one\"\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]",
                    1 => "HTTP/1.1 304 Not Modified\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    _ => "HTTP/1.1 403 Forbidden\r\nX-RateLimit-Remaining: 0\r\nRetry-After: 60\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                };
                stream.write_all(response.as_bytes()).unwrap();
            }
        });
        assert_eq!(get(&url, "application/json").unwrap(), "[]");
        // A second call makes no network request (the server expects conditional headers next).
        assert_eq!(get(&url, "application/json").unwrap(), "[]");
        let expire = || {
            let dir = crate::config::cache_dir().join("http");
            let path = std::fs::read_dir(dir)
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            let mut c: Cached = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            c.checked = 1;
            std::fs::write(path, serde_json::to_vec(&c).unwrap()).unwrap();
        };
        expire();
        assert_eq!(get(&url, "application/json").unwrap(), "[]");
        expire();
        assert!(get(&url, "application/json")
            .unwrap_err()
            .to_string()
            .contains("rate limit"));
        server.join().unwrap();
        assert!(get(&url, "application/json")
            .unwrap_err()
            .to_string()
            .contains("rate limit"));
    }
}
