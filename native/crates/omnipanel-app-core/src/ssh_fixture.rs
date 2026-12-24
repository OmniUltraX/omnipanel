//! 仅绑定 127.0.0.1 的 russh SSH 测试服务，为每个会话分配本地 PTY + /bin/bash
//! （`--norc --noprofile` + 夹具 OSC 133 钩子）。不再使用 /bin/sh（本机是 dash，
//! 没有 PROMPT_COMMAND / DEBUG trap，无法发出官方 shell-integration 标记）。

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use portable_pty::{CommandBuilder, MasterPty, NativePtySystem, PtySize, PtySystem};
use rand_core::OsRng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, Handler, Msg, Server as _, Session};
use russh::{Channel, ChannelId, Pty};
use std::sync::Mutex;
use tokio::net::TcpListener;

pub const FIXTURE_USER: &str = "mvp";
pub const FIXTURE_PASSWORD: &str = "mvp-test";

const FIXTURE_OSC133_HOOK: &str = include_str!("../resources/fixture-shell-osc133.bash");

fn fixture_osc133_rcfile() -> Result<std::path::PathBuf> {
    let path = std::env::temp_dir().join("omnipanel-native-fixture-osc133.bash");
    std::fs::write(&path, FIXTURE_OSC133_HOOK)
        .with_context(|| format!("write {}", path.display()))?;
    Ok(path)
}

pub struct LocalSshFixture {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    shutdown: tokio::sync::watch::Sender<bool>,
    active: Arc<Mutex<Vec<russh::server::Handle>>>,
}

impl std::fmt::Debug for LocalSshFixture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalSshFixture")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

impl LocalSshFixture {
    pub fn addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub fn shutdown(&self) {
        let _ = self.shutdown.send(true);
        let handles = std::mem::take(&mut *self.active.lock().unwrap_or_else(|e| e.into_inner()));
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            for handle in handles {
                rt.spawn(async move {
                    let _ = handle
                        .disconnect(
                            russh::Disconnect::ByApplication,
                            "test server stopped".into(),
                            "".into(),
                        )
                        .await;
                });
            }
        }
    }
}

pub type FixtureServer = LocalSshFixture;

pub async fn start_local_ssh_fixture() -> Result<LocalSshFixture> {
    start_test_ssh(None).await
}
pub async fn start_ssh_fixture_with_public_key(
    key: russh::keys::PublicKey,
) -> Result<LocalSshFixture> {
    start_test_ssh(Some(key)).await
}
async fn start_test_ssh(allowed_key: Option<russh::keys::PublicKey>) -> Result<LocalSshFixture> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .context("bind 127.0.0.1:0 for SSH fixture")?;
    let addr: SocketAddr = listener.local_addr()?;
    let host_key =
        PrivateKey::random(&mut OsRng, Algorithm::Ed25519).context("generate fixture host key")?;
    let config = russh::server::Config {
        inactivity_timeout: Some(Duration::from_secs(120)),
        auth_rejection_time: Duration::from_millis(20),
        auth_rejection_time_initial: Some(Duration::from_millis(0)),
        keys: vec![host_key],
        ..Default::default()
    };
    let config = Arc::new(config);
    let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);
    let active = Arc::new(Mutex::new(Vec::new()));
    let server_active = active.clone();
    tokio::spawn(async move {
        let mut server = FixtureServerImpl {
            allowed_key,
            active: server_active,
        };
        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                accepted = listener.accept() => {
                    match accepted {
                        Ok((stream, peer)) => {
                            if !peer.ip().is_loopback() {
                                tracing::warn!("ignoring non-loopback SSH fixture client {peer}");
                                continue;
                            }
                            let handler = server.new_client(Some(peer));
                            let config = config.clone();
                            tokio::spawn(async move {
                                if let Err(err) = russh::server::run_stream(config, stream, handler).await {
                                    tracing::debug!("ssh fixture session ended: {err:?}");
                                }
                            });
                        }
                        Err(err) => {
                            tracing::warn!("ssh fixture accept failed: {err}");
                            break;
                        }
                    }
                }
            }
        }
    });
    Ok(LocalSshFixture {
        host: "127.0.0.1".into(),
        port: addr.port(),
        user: FIXTURE_USER.into(),
        password: FIXTURE_PASSWORD.into(),
        shutdown: shutdown_tx,
        active,
    })
}

struct FixtureServerImpl {
    allowed_key: Option<russh::keys::PublicKey>,
    active: Arc<Mutex<Vec<russh::server::Handle>>>,
}

impl russh::server::Server for FixtureServerImpl {
    type Handler = FixtureHandler;

    fn new_client(&mut self, addr: Option<SocketAddr>) -> Self::Handler {
        if let Some(addr) = addr {
            if !addr.ip().is_loopback() {
                tracing::warn!("rejecting non-loopback SSH fixture client {addr}");
            }
        }
        FixtureHandler {
            allowed_key: self.allowed_key.clone(),
            active: self.active.clone(),
            pty: Arc::new(Mutex::new(None)),
            stop: Arc::new(AtomicBool::new(false)),
        }
    }
}

struct LivePty {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn std::io::Write + Send>,
    _child: Box<dyn portable_pty::Child + Send + Sync>,
}

struct FixtureHandler {
    allowed_key: Option<russh::keys::PublicKey>,
    active: Arc<Mutex<Vec<russh::server::Handle>>>,
    pty: Arc<Mutex<Option<LivePty>>>,
    stop: Arc<AtomicBool>,
}

impl FixtureHandler {
    fn spawn_shell(
        &self,
        cols: u16,
        rows: u16,
        channel: ChannelId,
        handle: russh::server::Handle,
    ) -> Result<()> {
        let system = NativePtySystem::default();
        let pair = system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("open fixture PTY")?;
        let mut cmd = CommandBuilder::new("/bin/bash");
        let rc = fixture_osc133_rcfile().context("write fixture OSC 133 hook")?;
        cmd.env("TERM", "xterm-256color");
        cmd.env("LANG", "C.UTF-8");
        cmd.env("HISTFILE", "/dev/null");
        cmd.env("HISTSIZE", "0");
        // GNU long options must come before short options. `bash -i --rcfile`
        // is parsed as an invalid option `--`.
        // Do NOT pass --norc together with --rcfile: bash 5.2.37 ignores the
        // rcfile in that combination (contrary to the man page), so OSC 133
        // never appears on the live PTY and 退出码 cannot be shown.
        // --rcfile already replaces ~/.bashrc; we do not source it here.
        cmd.arg("--noprofile");
        cmd.arg("--rcfile");
        cmd.arg(rc.as_os_str());
        cmd.arg("-i");
        let child = pair
            .slave
            .spawn_command(cmd)
            .context("spawn /bin/bash with fixture OSC 133 hook")?;
        let mut reader = pair.master.try_clone_reader().context("clone PTY reader")?;
        let writer = pair.master.take_writer().context("take PTY writer")?;
        let stop = self.stop.clone();
        let rt = tokio::runtime::Handle::current();
        std::thread::Builder::new()
            .name("ssh-fixture-pty-read".into())
            .spawn(move || {
                let mut buf = [0u8; 4096];
                loop {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    match std::io::Read::read(&mut reader, &mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            let data = russh::CryptoVec::from(&buf[..n]);
                            let handle = handle.clone();
                            let _ = rt.block_on(handle.data(channel, data));
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
            })
            .context("spawn PTY reader thread")?;
        let mut slot = self.pty.lock().unwrap_or_else(|e| e.into_inner());
        *slot = Some(LivePty {
            master: pair.master,
            writer,
            _child: child,
        });
        Ok(())
    }
}

impl Handler for FixtureHandler {
    type Error = russh::Error;

    fn auth_password(
        &mut self,
        user: &str,
        password: &str,
    ) -> impl Future<Output = Result<Auth, Self::Error>> + Send {
        let accept = user == FIXTURE_USER && password == FIXTURE_PASSWORD;
        async move {
            if accept {
                Ok(Auth::Accept)
            } else {
                Ok(Auth::reject())
            }
        }
    }

    fn auth_publickey(
        &mut self,
        user: &str,
        key: &russh::keys::PublicKey,
    ) -> impl Future<Output = Result<Auth, Self::Error>> + Send {
        let accept = user == FIXTURE_USER && self.allowed_key.as_ref() == Some(key);
        async move { Ok(if accept { Auth::Accept } else { Auth::reject() }) }
    }

    fn channel_open_session(
        &mut self,
        _channel: Channel<Msg>,
        _session: &mut Session,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send {
        async { Ok(true) }
    }

    fn pty_request(
        &mut self,
        channel: ChannelId,
        _term: &str,
        col_width: u32,
        row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        _modes: &[(Pty, u32)],
        session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        let handle = session.handle();
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(handle.clone());
        let cols = col_width.max(2) as u16;
        let rows = row_height.max(2) as u16;
        let result = self.spawn_shell(cols, rows, channel, handle);
        if result.is_ok() {
            let _ = session.channel_success(channel);
        } else {
            tracing::error!("fixture PTY/shell failed: {:?}", result.err());
            let _ = session.channel_failure(channel);
        }
        async { Ok(()) }
    }

    fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        // PTY is created in pty_request. If a client asked for a shell without
        // a PTY, start one with a default size.
        if self.pty.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            let handle = session.handle();
            if self.spawn_shell(80, 24, channel, handle).is_err() {
                let _ = session.channel_failure(channel);
            } else {
                let _ = session.channel_success(channel);
            }
        } else {
            let _ = session.channel_success(channel);
        }
        async { Ok(()) }
    }

    fn window_change_request(
        &mut self,
        channel: ChannelId,
        col_width: u32,
        row_height: u32,
        pix_width: u32,
        pix_height: u32,
        session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        if let Some(live) = self.pty.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = live.master.resize(PtySize {
                rows: row_height.max(2) as u16,
                cols: col_width.max(2) as u16,
                pixel_width: pix_width as u16,
                pixel_height: pix_height as u16,
            });
        }
        let _ = session.channel_success(channel);
        async { Ok(()) }
    }

    fn data(
        &mut self,
        _channel: ChannelId,
        data: &[u8],
        _session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        if let Some(live) = self.pty.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = std::io::Write::write_all(&mut live.writer, data);
            let _ = live.writer.flush();
        }
        async { Ok(()) }
    }

    fn channel_eof(
        &mut self,
        _channel: ChannelId,
        _session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        self.stop.store(true, Ordering::Relaxed);
        async { Ok(()) }
    }

    fn channel_close(
        &mut self,
        _channel: ChannelId,
        _session: &mut Session,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send {
        self.stop.store(true, Ordering::Relaxed);
        async { Ok(()) }
    }
}

impl Drop for LivePty {
    fn drop(&mut self) {
        let _ = self._child.kill();
        let _ = self._child.wait();
    }
}
impl Drop for FixtureHandler {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.pty.lock().unwrap_or_else(|e| e.into_inner()).take();
    }
}
