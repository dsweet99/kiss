use std::path::Path;

#[path = "workspace_selector_cache_fingerprints.rs"]
mod fingerprints;
#[path = "workspace_selector_cache_store.rs"]
mod store;
use fingerprints::workspace_lang_fingerprints;
pub(crate) use store::normalized_root;
#[cfg(test)]
use store::{cache_path, read_language_cache};
#[cfg(test)]
use fingerprints::{reset_workspace_fingerprint_computation_count, workspace_fingerprint_computation_count};
use store::{
    LangFingerprints, LanguageSelectorCache, PYTHON_CACHE_FILE, RUST_CACHE_FILE,
    cache_identity_matches, combined_files_fingerprint, drop_ignored_selectors, language_cache, language_cache_matches,
    persist_selector_cache_for_identity, read_all_language_caches,
    read_language_cache_for_identity,
};

#[path = "workspace_selector_cache_digest.rs"]
mod digest;
#[path = "workspace_selector_cache_fresh.rs"]
mod fresh;
#[path = "workspace_selector_cache_inventory.rs"]
mod inventory;
pub(crate) use fresh::{begin_inventory_session, forget_inventory};
pub(crate) use inventory::{
    rust_full_source_fingerprint, rust_selector_inputs_fingerprint_for_cache, support_gitignore,
};
#[path = "workspace_selector_cache_lookup.rs"]
mod lookup;
#[path = "workspace_selector_cache_python.rs"]
mod python_inventory;
#[cfg(test)]
pub(crate) use lookup::load_cached_workspace_selectors;
pub(crate) use lookup::{
    SelectorCountNeed, load_cached_python_workspace_selectors,
    load_cached_workspace_selectors_for_lang, load_workspace_selectors_for_count,
    python_selectors_for_rel_path, store_python_workspace_selectors,
};

pub(crate) fn store_workspace_selector_sets(
    repo_root: &Path,
    ignore: &[String],
    selectors: &crate::test_runner::language_keyed::LanguageKeyed<Vec<String>>,
    extras: crate::test_runner::language_keyed::LanguageKeyed<&[String]>,
) -> Option<String> {
    let crate::test_runner::language_keyed::LanguageKeyed { python, rust } = selectors;
    store_workspace_selectors(repo_root, ignore, python, rust, extras.python)
}

pub(crate) fn load_cached_workspace_selector_sets(
    repo_root: &Path,
    ignore: &[String],
    extras: crate::test_runner::language_keyed::LanguageKeyed<&[String]>,
    lang_filter: Option<kiss::Language>,
) -> Option<(
    crate::test_runner::language_keyed::LanguageKeyed<Vec<String>>,
    String,
)> {
    let (python, rust, fp) =
        load_cached_workspace_selectors_for_lang(repo_root, ignore, extras.python, lang_filter)?;
    Some((
        crate::test_runner::language_keyed::LanguageKeyed { python, rust },
        fp,
    ))
}

pub(crate) fn store_workspace_selectors(
    repo_root: &Path,
    ignore: &[String],
    python_selectors: &[String],
    rust_selectors: &[String],
    python_extra: &[String],
) -> Option<String> {
    let Ok(fps) = workspace_lang_fingerprints(repo_root, ignore) else {
        return None;
    };
    let root = normalized_root(repo_root);
    let python = language_cache(
        root.clone(),
        ignore,
        "python",
        fps.python.clone(),
        python_selectors,
        python_extra,
    );
    let rust = language_cache(
        root.clone(),
        ignore,
        "rust",
        fps.rust.clone(),
        rust_selectors,
        &[],
    );
    let python_ok = (!fps.has_python && python_selectors.is_empty() && python_extra.is_empty())
        || persist_selector_cache_for_identity(repo_root, PYTHON_CACHE_FILE, &python);
    let rust_ok = (!fps.has_rust && rust_selectors.is_empty())
        || persist_selector_cache_for_identity(repo_root, RUST_CACHE_FILE, &rust);
    if python_ok && rust_ok {
        rust_memo::remember_rust_selectors(&root, ignore, &fps.rust, rust_selectors);
        Some(combined_files_fingerprint(&fps))
    } else {
        None
    }
}

#[path = "workspace_selector_cache_rust.rs"]
mod rust_memo;
#[cfg(test)]
pub(crate) use rust_memo::clear_rust_selector_memo_for_tests;
pub(crate) use rust_memo::{
    cached_rust_selectors_if_rust_fingerprint_current, load_cached_rust_workspace_fingerprint,
    load_cached_rust_workspace_selectors, store_rust_workspace_selectors,
};

#[cfg(test)]
#[path = "workspace_selector_cache_test.rs"]
mod tests;
