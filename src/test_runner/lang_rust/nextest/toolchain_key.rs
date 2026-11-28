use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct RustToolchain {
    pub(crate) cargo: String,
    pub(crate) rustc: String,
    pub(crate) cargo_nextest: String,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct PersistedFileMeta {
    pub(super) path: PathBuf,
    pub(super) len: u64,
    pub(super) mtime_nanos: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct PersistedToolIdentityCacheKey {
    pub(super) cargo: PathBuf,
    pub(super) rustc: PathBuf,
    pub(super) cargo_meta: Option<(u64, Option<u64>)>,
    pub(super) cargo_nextest_meta: Option<(u64, Option<u64>)>,
    pub(super) config_metas: Vec<PersistedFileMeta>,
    pub(super) toolchain_metas: Vec<PersistedFileMeta>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ToolIdentityCacheKey {
    pub(super) cargo: PathBuf,
    pub(super) rustc: PathBuf,
    pub(super) cargo_meta: Option<(u64, Option<SystemTime>)>,
    pub(super) cargo_nextest_meta: Option<(u64, Option<SystemTime>)>,
    pub(super) config_metas: Vec<(PathBuf, u64, Option<SystemTime>)>,
    pub(super) toolchain_metas: Vec<(PathBuf, u64, Option<SystemTime>)>,
}

pub(super) fn system_time_to_nanos(ts: SystemTime) -> Option<u64> {
    ts.duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
}

pub(super) fn nanos_to_system_time(nanos: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_nanos(nanos)
}

pub(super) fn persist_meta(meta: Option<(u64, Option<SystemTime>)>) -> Option<(u64, Option<u64>)> {
    meta.map(|(len, mtime)| (len, mtime.and_then(system_time_to_nanos)))
}

pub(super) fn restore_meta(meta: Option<(u64, Option<u64>)>) -> Option<(u64, Option<SystemTime>)> {
    meta.map(|(len, mtime)| (len, mtime.map(nanos_to_system_time)))
}

pub(super) fn persist_path_metas(metas: &[(PathBuf, u64, Option<SystemTime>)]) -> Vec<PersistedFileMeta> {
    metas
        .iter()
        .map(|(path, len, mtime)| PersistedFileMeta {
            path: path.clone(),
            len: *len,
            mtime_nanos: mtime.and_then(system_time_to_nanos),
        })
        .collect()
}

pub(super) fn restore_path_metas(metas: &[PersistedFileMeta]) -> Vec<(PathBuf, u64, Option<SystemTime>)> {
    metas
        .iter()
        .map(|m| {
            (
                m.path.clone(),
                m.len,
                m.mtime_nanos.map(nanos_to_system_time),
            )
        })
        .collect()
}

impl ToolIdentityCacheKey {
    pub(super) fn to_persisted(&self) -> PersistedToolIdentityCacheKey {
        PersistedToolIdentityCacheKey {
            cargo: self.cargo.clone(),
            rustc: self.rustc.clone(),
            cargo_meta: persist_meta(self.cargo_meta),
            cargo_nextest_meta: persist_meta(self.cargo_nextest_meta),
            config_metas: persist_path_metas(&self.config_metas),
            toolchain_metas: persist_path_metas(&self.toolchain_metas),
        }
    }

    pub(super) fn from_persisted(key: PersistedToolIdentityCacheKey) -> Self {
        Self {
            cargo: key.cargo,
            rustc: key.rustc,
            cargo_meta: restore_meta(key.cargo_meta),
            cargo_nextest_meta: restore_meta(key.cargo_nextest_meta),
            config_metas: restore_path_metas(&key.config_metas),
            toolchain_metas: restore_path_metas(&key.toolchain_metas),
        }
    }
}
