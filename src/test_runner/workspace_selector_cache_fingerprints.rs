use std::io;
use std::path::Path;

use super::digest::flush_persisted_digests;
use super::store::LangFingerprints;
#[cfg(test)]
use super::store::normalized_root;
use super::{fresh, inventory, python_inventory};

#[cfg(test)]
static WORKSPACE_FINGERPRINT_COMPUTATIONS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
static COUNTED_FINGERPRINT_ROOT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub(super) fn workspace_lang_fingerprints(
    repo_root: &Path,
    ignore: &[String],
) -> io::Result<LangFingerprints> {
    if let Some(fingerprints) = fresh::recall_fingerprints(repo_root, ignore) {
        return Ok(fingerprints);
    }
    #[cfg(test)]
    if COUNTED_FINGERPRINT_ROOT
        .lock()
        .ok()
        .and_then(|root| root.clone())
        .is_some_and(|root| root == normalized_root(repo_root))
    {
        WORKSPACE_FINGERPRINT_COMPUTATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    let mut fps = inventory::workspace_lang_fingerprints_git(repo_root, ignore)
        .or_else(|_| inventory::workspace_lang_fingerprints_walk(repo_root, ignore))?;
    fps.python = python_inventory::mix_collection_inventory(repo_root, ignore, &fps.python)?;
    flush_persisted_digests(repo_root);
    fresh::remember_fingerprints(repo_root, ignore, &fps);
    Ok(fps)
}

#[cfg(test)]
pub(super) fn reset_workspace_fingerprint_computation_count(repo_root: &Path) {
    WORKSPACE_FINGERPRINT_COMPUTATIONS.store(0, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut root) = COUNTED_FINGERPRINT_ROOT.lock() {
        *root = Some(normalized_root(repo_root));
    }
}

#[cfg(test)]
pub(super) fn workspace_fingerprint_computation_count() -> usize {
    WORKSPACE_FINGERPRINT_COMPUTATIONS.load(std::sync::atomic::Ordering::Relaxed)
}
