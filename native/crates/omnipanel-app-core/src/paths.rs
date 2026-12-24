use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// 新壳 keyring 服务名。夹具 MVP 不读写系统钥匙串，只保留隔离常量。
pub const KEYRING_SERVICE: &str = "omnipanel-native";

/// 默认 updater 关闭，且本 crate 不包含 updater 客户端。
pub const UPDATER_ENABLED: bool = false;

const DEFAULT_DIR_NAME: &str = ".omnipd-native";
const LOCK_FILE_NAME: &str = "omnipanel-native.lock";

#[derive(Debug, Clone)]
pub struct NativePaths {
    pub root: PathBuf,
}

impl NativePaths {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn from_env() -> Self {
        Self::new(data_root_from_env())
    }

    pub fn ensure(&self) -> Result<()> {
        fs::create_dir_all(&self.root)
            .with_context(|| format!("create data root {}", self.root.display()))?;
        fs::create_dir_all(self.fixtures_dir())?;
        Ok(())
    }

    pub fn fixtures_dir(&self) -> PathBuf {
        self.root.join("fixtures")
    }

    pub fn fixture_db(&self) -> PathBuf {
        self.fixtures_dir().join("mvp-100k.sqlite")
    }

    /// Isolated connection-tree metadata (no production ~/.omnipd, no secrets).
    pub fn connections_path(&self) -> PathBuf {
        self.root.join("connections.json")
    }

    pub fn lock_path(&self) -> PathBuf {
        self.root.join(LOCK_FILE_NAME)
    }

    /// 尽力拿到单实例锁。失败不阻止 `--self-test`，只把冲突报告给调用方。
    pub fn try_lock_instance(&self) -> Result<InstanceLock> {
        self.ensure()?;
        InstanceLock::acquire(&self.lock_path())
    }
}

pub fn default_data_root() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join(DEFAULT_DIR_NAME)
}

pub fn data_root_from_env() -> PathBuf {
    if let Some(p) = std::env::var_os("OMNIPANEL_NATIVE_HOME") {
        let path = PathBuf::from(p);
        if !path.as_os_str().is_empty() {
            return path;
        }
    }
    default_data_root()
}

pub struct InstanceLock {
    file: fs::File,
    path: PathBuf,
}

impl InstanceLock {
    fn acquire(path: &Path) -> Result<Self> {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .read(true)
            .open(path)
            .with_context(|| format!("open lock {}", path.display()))?;
        try_exclusive_lock(&file).with_context(|| {
            format!(
                "another omnipanel-native instance may be holding {}",
                path.display()
            )
        })?;
        file.set_len(0)?;
        write!(file, "{}\n", std::process::id())?;
        Ok(Self {
            file,
            path: path.to_path_buf(),
        })
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = unlock_file(&self.file);
        let _ = self.path;
    }
}

#[cfg(unix)]
fn try_exclusive_lock(file: &fs::File) -> io::Result<()> {
    use std::os::unix::io::AsRawFd;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(unix)]
fn unlock_file(file: &fs::File) -> io::Result<()> {
    use std::os::unix::io::AsRawFd;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_UN) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(unix))]
fn try_exclusive_lock(_file: &fs::File) -> io::Result<()> {
    Ok(())
}

#[cfg(not(unix))]
fn unlock_file(_file: &fs::File) -> io::Result<()> {
    Ok(())
}
