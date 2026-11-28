use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::analyze_cache::fnv1a64;

pub(super) const SCHEMA_VERSION: &str = "workspace-test-selectors-v13";

pub(super) const PYTHON_CACHE_FILE: &str = "python_test_selectors.json";

pub(super) const RUST_CACHE_FILE: &str = "rust_test_selectors.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct LanguageSelectorCache {
    pub(super) schema_version: String,
    pub(super) language: String,
    pub(super) source_root: String,
    pub(super) ignore: Vec<String>,
    #[serde(default)]
    pub(super) collection_args: Vec<String>,
    #[serde(default)]
    pub(super) plugin_identities: Vec<String>,
    pub(super) files_fingerprint: String,
    pub(super) selectors: Vec<String>,
}

#[derive(Clone)]
pub(super) struct LangFingerprints {
    pub(super) python: String,
    pub(super) rust: String,
    pub(super) has_python: bool,
    pub(super) has_rust: bool,
}

pub(super) fn cache_path(repo_root: &Path, name: &str) -> PathBuf {
    crate::test_runner::test_state_dir(repo_root).join(name)
}

pub(super) fn identity_cache_name(
    name: &str,
    language: &str,
    ignore: &[String],
    collection_args: &[String],
    plugin_identities: &[String],
) -> String {
    let mut h = fnv1a64(
        0xcbf2_9ce4_8422_2325,
        b"workspace-selector-cache-identity-v1",
    );
    h = fnv1a64(h, &(language.len() as u64).to_le_bytes());
    h = fnv1a64(h, language.as_bytes());
    for (tag, values) in [
        (b"ignore".as_slice(), ignore),
        (b"collection-args".as_slice(), collection_args),
        (b"plugins".as_slice(), plugin_identities),
    ] {
        h = fnv1a64(h, tag);
        h = fnv1a64(h, &(values.len() as u64).to_le_bytes());
        for value in values {
            h = fnv1a64(h, &(value.len() as u64).to_le_bytes());
            h = fnv1a64(h, value.as_bytes());
        }
    }
    let stem = name.strip_suffix(".json").unwrap_or(name);
    format!("{stem}.{h:016x}.json")
}

pub(super) fn combined_files_fingerprint(fp: &LangFingerprints) -> String {
    format!("{}:{}", fp.python, fp.rust)
}

pub(crate) fn normalized_root(repo_root: &Path) -> String {
    repo_root
        .canonicalize()
        .unwrap_or_else(|_| repo_root.to_path_buf())
        .to_string_lossy()
        .to_string()
}

pub(super) fn read_cache_at(path: &Path) -> Option<LanguageSelectorCache> {
    let bytes = fs::read(path).ok()?;
    let cache: LanguageSelectorCache = serde_json::from_slice(&bytes).ok()?;
    (cache.schema_version == SCHEMA_VERSION).then_some(cache)
}

pub(super) fn write_cache_at(path: &Path, cache: &LanguageSelectorCache) -> io::Result<()> {
    let mut body = serde_json::to_vec(cache).map_err(io::Error::other)?;
    body.push(b'\n');
    if fs::read(path).is_ok_and(|existing| existing == body) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "tmp.{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let mut file = File::create(&tmp)?;
    file.write_all(&body)?;
    drop(file);
    fs::rename(tmp, path)?;
    Ok(())
}

pub(super) fn cache_identity_matches(
    cache: &LanguageSelectorCache,
    repo_root: &Path,
    ignore: &[String],
    collection_args: &[String],
    plugin_identities: &[String],
) -> bool {
    cache.source_root == normalized_root(repo_root)
        && cache.ignore == ignore
        && cache.collection_args == collection_args
        && cache.plugin_identities == plugin_identities
}

pub(super) fn language_cache_matches(
    cache: &LanguageSelectorCache,
    repo_root: &Path,
    ignore: &[String],
    collection_args: &[String],
    plugin_identities: &[String],
    fingerprint: &str,
) -> bool {
    cache_identity_matches(cache, repo_root, ignore, collection_args, plugin_identities)
        && cache.files_fingerprint == fingerprint
}

pub(super) fn read_language_cache(repo_root: &Path, name: &str) -> Option<LanguageSelectorCache> {
    read_cache_at(&cache_path(repo_root, name))
}

pub(super) fn read_all_language_caches(repo_root: &Path, name: &str) -> Vec<LanguageSelectorCache> {
    let stem = name.strip_suffix(".json").unwrap_or(name);
    let keyed_prefix = format!("{stem}.");
    let mut paths = Vec::new();
    for dir in [crate::test_runner::test_state_dir(repo_root)] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        paths.extend(
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    let Some(file_name) = path.file_name().and_then(|value| value.to_str()) else {
                        return false;
                    };
                    file_name == name
                        || (file_name.starts_with(&keyed_prefix) && file_name.ends_with(".json"))
                }),
        );
    }
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| read_cache_at(&path))
        .collect()
}

pub(super) fn read_language_cache_for_identity(
    repo_root: &Path,
    name: &str,
    language: &str,
    ignore: &[String],
    collection_args: &[String],
    plugin_identities: &[String],
) -> Option<LanguageSelectorCache> {
    let keyed = identity_cache_name(name, language, ignore, collection_args, plugin_identities);
    read_language_cache(repo_root, &keyed).or_else(|| {
        let cache = read_language_cache(repo_root, name)?;
        cache_identity_matches(
            &cache,
            repo_root,
            ignore,
            collection_args,
            plugin_identities,
        )
        .then_some(cache)
    })
}

pub(super) fn persist_selector_cache(
    repo_root: &Path,
    name: &str,
    cache: &LanguageSelectorCache,
) -> bool {
    write_cache_at(&cache_path(repo_root, name), cache).is_ok()
}

pub(super) fn persist_selector_cache_for_identity(
    repo_root: &Path,
    name: &str,
    cache: &LanguageSelectorCache,
) -> bool {
    let keyed = identity_cache_name(
        name,
        &cache.language,
        &cache.ignore,
        &cache.collection_args,
        &cache.plugin_identities,
    );
    let keyed_ok = persist_selector_cache(repo_root, &keyed, cache);
    let latest_ok = persist_selector_cache(repo_root, name, cache);
    keyed_ok || latest_ok
}

pub(super) fn language_cache(
    root: String,
    ignore: &[String],
    language: &str,
    fingerprint: String,
    selectors: &[String],
    collection_args: &[String],
) -> LanguageSelectorCache {
    LanguageSelectorCache {
        schema_version: SCHEMA_VERSION.to_string(),
        language: language.to_string(),
        source_root: root,
        ignore: ignore.to_vec(),
        collection_args: collection_args.to_vec(),
        plugin_identities: if language == "python" {
            kiss::TestSectionConfig::load().pytest_plugins
        } else {
            Vec::new()
        },
        files_fingerprint: fingerprint,
        selectors: selectors.to_vec(),
    }
}

pub(super) fn drop_ignored_selectors(mut selectors: Vec<String>, ignore: &[String]) -> Vec<String> {
    selectors.retain(|selector| !kiss::selector_ignored_by_prefixes(selector, ignore));
    selectors
}
