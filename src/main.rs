#[cfg(windows)]
mod disk;
use std::{
    hash::{BuildHasher, RandomState},
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::Command,
    time::{Duration, Instant},
};
fn nonce() -> String {
    format!(
        "{:016x}{:016x}",
        RandomState::new().hash_one(1),
        RandomState::new().hash_one(2)
    )
}
#[derive(Default)]
struct State {
    root: String,
    options: Vec<(String, std::path::PathBuf, [u32; 13])>,
    pending: Option<(String, Instant, disk::Candidate)>,
}
impl State {
    fn call(&mut self, body: &str) -> Option<String> {
        let pending = self.pending.take();
        let (action, arg) = body.split_once('\n')?;
        match action {
            "scan" => {
                *self = Self::default();
                let Some((rows, skip)) = disk::scan(arg) else {
                    return Some("Blocked or changed. Use a readable, local C: or D: project with at least two folders. Redirects, protected folders and unsupported names are excluded.".into());
                };
                self.root = arg.into();
                let mut result = format!("OK\t{skip}");
                for (size, name) in rows {
                    result += &format!("\nrow\t{size}\t{name}")
                }
                for p in ["debug", "release"] {
                    let c = match disk::candidate(arg, p) {
                        Ok(c) => c,
                        Err(why) => {
                            result += &format!("\nwhy\t{p}\t{why}");
                            continue;
                        }
                    };
                    {
                        let id = nonce();
                        result += &format!("\n{id}\t{}\t{}", c.size, c.path.display());
                        self.options.push((id, c.path, c.stamp))
                    }
                }
                Some(result)
            }
            "preview" => {
                let (_, path, stamp) = self.options.iter().find(|e| e.0 == arg)?;
                let c = match disk::candidate(
                    &self.root,
                    if path.starts_with(std::path::Path::new(&self.root).join("target/debug")) {
                        "debug"
                    } else {
                        "release"
                    },
                ) {
                    Ok(c) => c,
                    Err(reason) => return Some(format!("Blocked or changed. {reason}")),
                };
                if c.path != *path || c.stamp != *stamp {
                    return Some(
                        "Blocked or changed. The file no longer matches your scan. Scan again."
                            .into(),
                    );
                }
                let id = nonce();
                let result = format!("OK\t{id}\t{}\t{}", c.size, c.path.display());
                self.pending = Some((id, Instant::now(), c));
                Some(result)
            }
            "confirm" => {
                let Some((id, time, c)) = pending else {
                    return Some("Preview expired or cancelled. Scan again.".into());
                };
                if id != arg || time.elapsed() > Duration::from_secs(30) {
                    return None;
                }
                self.options.clear();
                let before = disk::free(&self.root)?;
                let estimate = c.size;
                if !c.remove() {
                    return Some(
                        "Windows declined removal or the file changed. Scan again.".into(),
                    );
                }
                let observed = disk::free(&self.root)
                    .map(|n| (n as i128 - before as i128).to_string())
                    .unwrap_or("unavailable".into());
                Some(format!("OK\t{estimate}\t{observed}"))
            }
            "cancel" => Some("OK".into()),
            _ => None,
        }
    }
}
fn serve(mut client: TcpStream, host: &str, key: &str, state: &mut State) -> Option<()> {
    client.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    client
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    let mut bytes = vec![];
    for b in (&mut client).take(8192).bytes() {
        bytes.push(b.ok()?);
        if bytes.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let headers = std::str::from_utf8(&bytes).ok()?;
    let mut lines = headers.lines();
    let first = lines.next()?;
    let field = |k: &str| {
        lines
            .clone()
            .filter_map(|l| l.split_once(':'))
            .find(|(n, _)| n.eq_ignore_ascii_case(k))
            .map(|(_, v)| v.trim())
    };
    if field("Host")? != host {
        return None;
    }
    let (mime, data) = if first == format!("GET /{key} HTTP/1.1") {
        ("text/html", include_str!("index.html").to_owned())
    } else {
        if first != format!("POST /{key} HTTP/1.1")
            || field("Origin")? != format!("http://{host}")
            || field("X-CacheScope")? != "1"
        {
            return None;
        }
        let n: usize = field("Content-Length")?.parse().ok()?;
        if n > 512 {
            return None;
        }
        let mut b = vec![0; n];
        client.read_exact(&mut b).ok()?;
        (
            "text/plain",
            state
                .call(std::str::from_utf8(&b).ok()?)
                .unwrap_or("Blocked or changed. Check the project path and scan again.".into()),
        )
    };
    write!(client,"HTTP/1.1 200 OK\r\nContent-Type: {mime}; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{data}",data.len()).ok()
}
fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let host = listener.local_addr()?.to_string();
    let key = nonce();
    let url = format!("http://{host}/{key}");
    println!("{url}");
    if !std::env::args().any(|s| s == "--no-browser") {
        let _ = Command::new(r"C:\Windows\explorer.exe").arg(url).spawn();
    }
    let mut state = State::default();
    listener.set_nonblocking(true)?;
    loop {
        if state
            .pending
            .as_ref()
            .is_some_and(|x| x.1.elapsed() > Duration::from_secs(30))
        {
            state.pending = None
        }
        if let Ok((c, _)) = listener.accept() {
            // Windows can inherit the listener's nonblocking mode.
            if c.set_nonblocking(false).is_ok() {
                let _ = serve(c, &host, &key, &mut state);
            }
        } else {
            std::thread::sleep(Duration::from_millis(30))
        }
    }
}

// Exercise the actual HTTP entry point on non-Windows CI without filesystem access.
#[cfg(not(windows))]
mod disk {
    pub struct Candidate {
        pub path: std::path::PathBuf,
        pub size: u64,
        pub stamp: [u32; 13],
    }
    impl Candidate {
        pub fn remove(self) -> bool {
            false
        }
    }
    pub fn candidate(_: &str, _: &str) -> Result<Candidate, &'static str> {
        Err("Windows required")
    }
    pub fn scan(_: &str) -> Option<(Vec<(u64, String)>, usize)> {
        None
    }
    pub fn free(_: &str) -> Option<u64> {
        None
    }
}
