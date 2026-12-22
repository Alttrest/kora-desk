use std::env;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub enum Event {
    Json(Value),
    Error(String),
    Diagnostic(String),
    Closed,
}

enum CommandToProcess {
    Json(Value),
    Shutdown,
}

#[derive(Clone)]
pub struct Bridge {
    tx: Sender<CommandToProcess>,
    next_id: Arc<AtomicU64>,
}

impl Bridge {
    pub fn request(&self, method: &str, params: Value) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let _ = self.tx.send(CommandToProcess::Json(
            json!({"id":id,"method":method,"params":params}),
        ));
        id
    }

    pub fn notify(&self, method: &str) {
        let _ = self
            .tx
            .send(CommandToProcess::Json(json!({"method":method})));
    }

    pub fn reply(&self, id: Value, result: Value) {
        let _ = self
            .tx
            .send(CommandToProcess::Json(json!({"id":id,"result":result})));
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(CommandToProcess::Shutdown);
    }
}

pub fn start(events: async_channel::Sender<Event>, cwd: PathBuf) -> Bridge {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let (mut child, disabled) = match launch(&cwd) {
            Ok(c) => c,
            Err(e) => {
                let _ = events.send_blocking(Event::Error(e));
                return;
            }
        };
        for name in disabled {
            let _ = events.send_blocking(Event::Diagnostic(format!(
                "{name} yerel MCP sunucusuna ulaşılamadı; bu Codex Desk oturumunda geçici olarak kapatıldı."
            )));
        }
        let job = Job::attach(&child).ok();
        if job.is_none() {
            let _ = events.send_blocking(Event::Error(
                "Windows Job Object kurulamadı; süreç temizliği güvenilir değil".into(),
            ));
            let _ = child.kill();
            let _ = child.wait();
            return;
        }

        let stdout = child.stdout.take().expect("stdout pipe");
        let stderr = child.stderr.take().expect("stderr pipe");
        let output = events.clone();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => match serde_json::from_str(&line) {
                        Ok(value) => {
                            let _ = output.send_blocking(Event::Json(value));
                        }
                        Err(_) => {
                            let _ = output.send_blocking(Event::Error(format!(
                                "Protokol satırı ayrıştırılamadı: {}",
                                line.chars().take(180).collect::<String>()
                            )));
                        }
                    },
                    Err(e) => {
                        let _ = output.send_blocking(Event::Error(e.to_string()));
                        break;
                    }
                }
            }
            let _ = output.send_blocking(Event::Closed);
        });
        let errors = events.clone();
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().flatten() {
                let lower = line.to_ascii_lowercase();
                if lower.contains("mcp") && (lower.contains("error") || lower.contains("failed")) {
                    let _ = errors.send_blocking(Event::Diagnostic("Bir MCP araç bağlantısı şu anda kullanılamıyor. Codex oturumu çalışmaya devam edebilir.".into()));
                }
            }
        });

        let mut stdin = child.stdin.take().expect("stdin pipe");
        while let Ok(message) = rx.recv() {
            match message {
                CommandToProcess::Json(value) => {
                    if writeln!(stdin, "{value}")
                        .and_then(|_| stdin.flush())
                        .is_err()
                    {
                        let _ = events
                            .send_blocking(Event::Error("Codex bağlantısına yazılamadı".into()));
                        break;
                    }
                }
                CommandToProcess::Shutdown => break,
            }
        }
        drop(stdin);
        if child.try_wait().ok().flatten().is_none() {
            let _ = child.kill();
        }
        let _ = child.wait();
        drop(job);
    });
    Bridge {
        tx,
        next_id: Arc::new(AtomicU64::new(1)),
    }
}

fn resolve_codex() -> Option<PathBuf> {
    if let Some(path) = env::var_os("CODEX_DESK_CODEX_PATH") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            for name in ["codex.exe", "codex.cmd"] {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    // WindowsApps denies directory enumeration to ordinary desktop processes.
    // Query the installed package once, then use its exact executable path.
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command",
            "(Get-AppxPackage -Name OpenAI.Codex | Sort-Object Version -Descending | Select-Object -First 1).InstallLocation"])
        .creation_flags(CREATE_NO_WINDOW)
        .output().ok()?;
    if !output.status.success() {
        return None;
    }
    let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if root.is_empty() {
        return None;
    }
    let path = PathBuf::from(root)
        .join("app")
        .join("resources")
        .join("codex.exe");
    path.is_file().then_some(path)
}

fn launch(cwd: &PathBuf) -> Result<(Child, Vec<String>), String> {
    let path = resolve_codex().ok_or("PATH üzerinde codex.exe veya codex.cmd bulunamadı")?;
    let disabled = unavailable_local_mcp();
    let mut cmd = if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("cmd"))
    {
        let mut c = Command::new("cmd.exe");
        c.args(["/d", "/s", "/c"]);
        let overrides = disabled
            .iter()
            .map(|name| format!(" -c mcp_servers.{name}.enabled=false"))
            .collect::<String>();
        c.arg(format!(
            "\"\"{}\" app-server --stdio{}\"",
            path.display(),
            overrides
        ));
        c
    } else {
        let mut c = Command::new(path);
        c.args(["app-server", "--stdio"]);
        for name in &disabled {
            c.args(["-c", &format!("mcp_servers.{name}.enabled=false")]);
        }
        c
    };
    cmd.current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
        .map(|child| (child, disabled))
        .map_err(|e| format!("Codex başlatılamadı: {e}"))
}

fn unavailable_local_mcp() -> Vec<String> {
    let home = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".codex")));
    let Some(home) = home else {
        return vec![];
    };
    let Ok(raw) = std::fs::read_to_string(home.join("config.toml")) else {
        return vec![];
    };
    let Ok(config) = raw.parse::<toml::Table>() else {
        return vec![];
    };
    let Some(servers) = config.get("mcp_servers").and_then(toml::Value::as_table) else {
        return vec![];
    };
    servers
        .iter()
        .filter_map(|(name, entry)| {
            if !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return None;
            }
            if entry.get("enabled").and_then(toml::Value::as_bool) == Some(false) {
                return None;
            }
            let raw = entry.get("url")?.as_str()?;
            let url = url::Url::parse(raw).ok()?;
            if !matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")) {
                return None;
            }
            let port = url.port_or_known_default()?;
            let host = if url.host_str() == Some("localhost") {
                "127.0.0.1"
            } else {
                url.host_str()?
            };
            let address = format!("{host}:{port}").parse::<SocketAddr>().ok()?;
            TcpStream::connect_timeout(&address, Duration::from_millis(200))
                .is_err()
                .then_some(name.clone())
        })
        .collect()
}

struct Job(HANDLE);

impl Job {
    fn attach(child: &Child) -> Result<Self, String> {
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return Err("CreateJobObjectW".into());
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of_val(&info) as u32,
            );
            if ok == 0 {
                CloseHandle(job);
                return Err("SetInformationJobObject".into());
            }
            let process = child.as_raw_handle() as HANDLE;
            if AssignProcessToJobObject(job, process) == 0 {
                CloseHandle(job);
                return Err("AssignProcessToJobObject".into());
            }
            Ok(Self(job))
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn resolved_codex_path_is_a_file_when_available() {
        if let Some(path) = super::resolve_codex() {
            assert!(path.is_file(), "{}", path.display());
        }
    }
}
