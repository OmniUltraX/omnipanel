use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use omnipanel_error::OmniError;
use omnipanel_ssh::{SshConfig, SshEvent, SshSession, SshSink};
use tokio::sync::mpsc;

/// 输出通道容量。满时丢弃并计数，避免 UI / 解析跟不上时无界增长。
pub const OUTPUT_BACKPRESSURE_BOUND: usize = 256;

pub fn output_backpressure_bound() -> usize {
    OUTPUT_BACKPRESSURE_BOUND
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SshLinkStatus {
    Connecting,
    Connected,
    Backpressured,
    Disconnected,
    Failed,
}

#[derive(Debug, Clone)]
pub enum SshLinkEvent {
    Data(Vec<u8>),
    Exit(Option<u32>),
    Disconnected,
    Dropped { count: u64 },
    Error(String),
}

struct LinkInner {
    session: Option<SshSession>,
    local: Option<std::sync::Mutex<crate::local_pty_core::Terminal>>,
    rx: tokio::sync::Mutex<mpsc::Receiver<SshLinkEvent>>,
    dropped: Arc<AtomicU64>,
    closed: Arc<AtomicBool>,
    saw_backpressure: Arc<AtomicBool>,
    write_attempts: AtomicU64,
}

#[derive(Clone)]
pub struct SshLink {
    inner: Arc<LinkInner>,
}

impl SshLink {
    pub fn clone_handle(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }

    pub fn write(&self, data: &[u8]) -> Result<()> {
        if self.inner.closed.load(Ordering::Relaxed) {
            bail!("SSH session is closed");
        }
        self.inner.write_attempts.fetch_add(1, Ordering::Relaxed);
        if let Some(local) = &self.inner.local {
            return local
                .lock()
                .map_err(|_| anyhow::anyhow!("local PTY lock poisoned"))?
                .write(data);
        }
        self.inner
            .session
            .as_ref()
            .context("session unavailable")?
            .write(data)
            .map_err(map_omni)
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<()> {
        if cols == 0 || rows == 0 {
            bail!("PTY dimensions must be positive");
        }
        if let Some(local) = &self.inner.local {
            return local
                .lock()
                .map_err(|_| anyhow::anyhow!("local PTY lock poisoned"))?
                .resize(cols, rows);
        }
        self.inner
            .session
            .as_ref()
            .context("session unavailable")?
            .resize(cols, rows)
            .map_err(map_omni)
    }

    pub fn close_now(&self) {
        self.inner.closed.store(true, Ordering::Relaxed);
        if let Some(local) = &self.inner.local {
            let _ = local.lock().map(|mut terminal| terminal.kill());
        }
    }
    pub async fn disconnect(&self) {
        self.close_now();
        if let Some(session) = &self.inner.session {
            session.disconnect().await;
        }
    }

    pub fn is_closed(&self) -> bool {
        self.inner.closed.load(Ordering::Relaxed)
            || self.inner.session.as_ref().is_some_and(|s| s.is_closed())
    }

    /// Shared, content-free transport diagnostic: resize/PTY output are not writes.
    pub fn write_attempt_count(&self) -> u64 {
        self.inner.write_attempts.load(Ordering::Relaxed)
    }

    pub fn dropped_count(&self) -> u64 {
        self.inner.dropped.load(Ordering::Relaxed)
    }

    pub fn status(&self) -> SshLinkStatus {
        if self.is_closed() {
            SshLinkStatus::Disconnected
        } else if self.inner.saw_backpressure.load(Ordering::Relaxed) {
            SshLinkStatus::Backpressured
        } else {
            SshLinkStatus::Connected
        }
    }

    pub async fn recv(&self) -> Option<SshLinkEvent> {
        self.inner.rx.lock().await.recv().await
    }

    pub fn try_recv_all(&self) -> Vec<SshLinkEvent> {
        let mut out = Vec::new();
        if let Ok(mut rx) = self.inner.rx.try_lock() {
            while let Ok(ev) = rx.try_recv() {
                out.push(ev);
            }
        }
        out
    }

    pub async fn wait_output_contains(&self, needle: &str, timeout: Duration) -> Result<bool> {
        let deadline = Instant::now() + timeout;
        let mut acc = String::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(acc.contains(needle));
            }
            match tokio::time::timeout(left, self.recv()).await {
                Ok(Some(SshLinkEvent::Data(bytes))) => {
                    acc.push_str(&String::from_utf8_lossy(&bytes));
                    if acc.contains(needle) {
                        return Ok(true);
                    }
                }
                Ok(Some(SshLinkEvent::Error(err))) => bail!("ssh error: {err}"),
                Ok(Some(SshLinkEvent::Disconnected | SshLinkEvent::Exit(_))) => {
                    return Ok(acc.contains(needle));
                }
                Ok(Some(_)) => {}
                Ok(None) => return Ok(acc.contains(needle)),
                Err(_) => return Ok(acc.contains(needle)),
            }
        }
    }
}

pub async fn connect_local_session(config: SshConfig, cols: u16, rows: u16) -> Result<SshLink> {
    connect_ssh(config, cols, rows, None).await
}
/// Only explicit in-memory PEM is allowed in native production. Never fall
/// through to the official key_path=auto discovery or production keyring.
pub async fn connect_verified_ssh(
    config: SshConfig,
    cols: u16,
    rows: u16,
    pin: String,
) -> Result<SshLink> {
    if pin.is_empty() {
        bail!("host key must be explicitly trusted");
    }
    if let omnipanel_ssh::SshAuth::PrivateKey { pem, key_path, .. } = &config.auth {
        if pem.as_ref().is_none_or(|p| p.trim().is_empty()) || key_path.is_some() {
            bail!("仅允许本次显式粘贴的内存PEM；不扫描/读取用户私钥文件");
        }
    }
    connect_ssh(config, cols, rows, Some(pin)).await
}
async fn connect_ssh(
    config: SshConfig,
    cols: u16,
    rows: u16,
    pin: Option<String>,
) -> Result<SshLink> {
    let (tx, rx) = mpsc::channel::<SshLinkEvent>(OUTPUT_BACKPRESSURE_BOUND);
    let dropped = Arc::new(AtomicU64::new(0));
    let saw_backpressure = Arc::new(AtomicBool::new(false));
    let dropped_for_sink = dropped.clone();
    let backpressure_for_sink = saw_backpressure.clone();
    let sink: SshSink = Arc::new(move |event: SshEvent| {
        let mapped = match event {
            SshEvent::Data(bytes) => SshLinkEvent::Data(bytes),
            SshEvent::Exit(code) => SshLinkEvent::Exit(code),
            SshEvent::Disconnected => SshLinkEvent::Disconnected,
        };
        if tx.try_send(mapped).is_err() {
            dropped_for_sink.fetch_add(1, Ordering::Relaxed);
            backpressure_for_sink.store(true, Ordering::Relaxed);
        }
    });
    let session = match pin {
        Some(pin) => SshSession::connect_verified(config, cols, rows, sink, pin).await,
        None => SshSession::connect(config, cols, rows, sink).await,
    }
    .map_err(map_omni)
    .context("SSH connection/authentication failed")?;
    Ok(SshLink {
        inner: Arc::new(LinkInner {
            session: Some(session),
            local: None,
            rx: tokio::sync::Mutex::new(rx),
            dropped,
            closed: Arc::new(AtomicBool::new(false)),
            saw_backpressure,
            write_attempts: AtomicU64::new(0),
        }),
    })
}

fn map_omni(err: OmniError) -> anyhow::Error {
    anyhow::anyhow!("{err}")
}

/// Real local shell using the extracted official0.8.58 portable-PTY core.
/// Bounded blocking_send applies backpressure without silently deleting output.
pub fn spawn_local_pty(config: crate::local_pty_core::TerminalConfig) -> Result<SshLink> {
    let mut terminal = crate::local_pty_core::Terminal::new(config)?;
    let mut reader = terminal
        .take_reader()
        .context("local PTY reader unavailable")?;
    let (tx, rx) = mpsc::channel(OUTPUT_BACKPRESSURE_BOUND);
    let closed = Arc::new(AtomicBool::new(false));
    let reader_closed = closed.clone();
    std::thread::Builder::new()
        .name("native-local-pty-reader".into())
        .spawn(move || {
            use std::io::Read;
            let mut bytes = [0u8; 16384];
            loop {
                match reader.read(&mut bytes) {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx
                            .blocking_send(SshLinkEvent::Data(bytes[..n].to_vec()))
                            .is_err()
                        {
                            break;
                        }
                    }
                    Err(e) if pty_reader_closed(&e) => break,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => {
                        let _ = tx.blocking_send(SshLinkEvent::Error("本地PTY读取失败".into()));
                        break;
                    }
                }
            }
            reader_closed.store(true, Ordering::Relaxed);
            let _ = tx.blocking_send(SshLinkEvent::Disconnected);
        })?;
    Ok(SshLink {
        inner: Arc::new(LinkInner {
            session: None,
            local: Some(std::sync::Mutex::new(terminal)),
            rx: tokio::sync::Mutex::new(rx),
            dropped: Arc::new(AtomicU64::new(0)),
            closed,
            saw_backpressure: Arc::new(AtomicBool::new(false)),
            write_attempts: AtomicU64::new(0),
        }),
    })
}

fn pty_reader_closed(err: &std::io::Error) -> bool {
    if err.kind() == std::io::ErrorKind::BrokenPipe {
        return true;
    }
    #[cfg(unix)]
    {
        err.raw_os_error() == Some(libc::EIO)
    }
    #[cfg(windows)]
    {
        // ERROR_BROKEN_PIPE / ERROR_NO_DATA when the ConPTY reader is closed.
        matches!(err.raw_os_error(), Some(109 | 232))
    }
    #[cfg(not(any(unix, windows)))]
    {
        false
    }
}
