use std::path::Path;
use std::sync::Mutex;

use crate::config::{ConfigError, apply_lenient_string_list, parse_string_list_key};
use crate::test_section_config::TestSectionConfig;
use crate::test_toml::{nextest_jobs_key, parse_positive_usize};

impl TestSectionConfig {
    pub fn load() -> Self {
        let mut c = Self::default();
        let path = crate::config::active_kissconfig_path();
        if let Ok(s) = std::fs::read_to_string(&path) {
            merge_from_toml(&mut c, &s, path.parent());
        }
        c
    }

    pub fn try_load() -> Result<Self, ConfigError> {
        let mut c = Self::default();
        let path = crate::config::active_kissconfig_path();
        if let Ok(s) = std::fs::read_to_string(&path) {
            c.try_merge_from_toml(&s, path.parent())?;
        }
        Ok(c)
    }

    pub fn load_from(path: &Path) -> Self {
        let mut c = Self::load();
        if let Ok(s) = std::fs::read_to_string(path) {
            merge_from_toml(&mut c, &s, path.parent());
        }
        c
    }

    pub fn try_load_from(path: &Path) -> Result<Self, ConfigError> {
        let mut c = Self::try_load()?;
        let s = std::fs::read_to_string(path).map_err(|e| ConfigError::IoError {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
        c.try_merge_from_toml(&s, path.parent())?;
        Ok(c)
    }

    pub fn try_load_path_only(path: &Path) -> Result<Self, ConfigError> {
        let mut c = Self::default();
        if !path.exists() {
            return Ok(c);
        }
        let s = std::fs::read_to_string(path).map_err(|e| ConfigError::IoError {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
        c.try_merge_from_toml(&s, path.parent())?;
        Ok(c)
    }

    fn try_merge_from_toml(
        &mut self,
        toml_str: &str,
        repo_root: Option<&Path>,
    ) -> Result<(), ConfigError> {
        let value = toml_str
            .parse::<toml::Table>()
            .map_err(|e| ConfigError::ParseError {
                message: e.to_string(),
            })?;
        if let Some(t) = value.get("test").and_then(|v| v.as_table()) {
            crate::test_toml::check_test_section_keys(t)?;
            apply_strict_runtime(self, t, repo_root)?;
        }
        apply_language_job_keys_strict(self, &value)
    }
}

fn merge_from_toml(config: &mut TestSectionConfig, toml_str: &str, repo_root: Option<&Path>) {
    let Some(value) = parse_table_memoized(toml_str) else {
        return;
    };
    if let Some(t) = value.get("test").and_then(|v| v.as_table()) {
        match crate::test_toml::check_test_section_keys(t) {
            Ok(()) => apply_lenient_runtime(config, t, repo_root),
            Err(e) => eprintln!("Error: {e}"),
        }
    }
    apply_language_job_keys_lenient(config, &value);
}

fn parse_table_memoized(toml_str: &str) -> Option<toml::Table> {
    static LAST: Mutex<Option<(String, toml::Table)>> = Mutex::new(None);
    if let Ok(last) = LAST.lock()
        && let Some((text, table)) = last.as_ref()
        && text == toml_str
    {
        return Some(table.clone());
    }
    let table = toml_str.parse::<toml::Table>().ok()?;
    if let Ok(mut last) = LAST.lock() {
        *last = Some((toml_str.to_string(), table.clone()));
    }
    Some(table)
}

fn apply_strict_runtime(
    config: &mut TestSectionConfig,
    table: &toml::Table,
    repo_root: Option<&std::path::Path>,
) -> Result<(), ConfigError> {
    if let Some(v) = table.get("main_branch") {
        config.main_branch = Some(
            v.as_str()
                .ok_or_else(|| ConfigError::InvalidValue {
                    key: "main_branch".into(),
                    message: "expected string".into(),
                })?
                .to_string(),
        );
    }
    if let Some(v) = table.get("num_jobs") {
        config.num_jobs = parse_positive_usize(v, "num_jobs")?;
    }
    if let Some(v) = table.get("pytest_plugins") {
        config.pytest_plugins = parse_string_list_key(v, "pytest_plugins", "plugin names")?;
    }
    if let Some(v) = table.get("ignore") {
        config.ignore = parse_string_list_key(v, "ignore", "ignore patterns")?;
    }
    if let Some(v) = table.get("cache").and_then(|v| v.as_table()) {
        config.cache_policy = crate::test_cache_policy::TestCachePolicy::parse_table(v, repo_root)?;
    }
    Ok(())
}

fn apply_lenient_positive_usize(table: &toml::Table, key: &str, dest: &mut usize) {
    if let Some(v) = table.get(key) {
        match parse_positive_usize(v, key) {
            Ok(n) => *dest = n,
            Err(_) => eprintln!("Warning: Config key '{key}' expected a positive integer"),
        }
    }
}

fn apply_lenient_runtime(
    config: &mut TestSectionConfig,
    table: &toml::Table,
    repo_root: Option<&std::path::Path>,
) {
    if let Some(v) = table.get("main_branch") {
        if let Some(s) = v.as_str() {
            config.main_branch = Some(s.to_string());
        } else {
            eprintln!("Warning: Config key 'main_branch' expected string");
        }
    }
    apply_lenient_positive_usize(table, "num_jobs", &mut config.num_jobs);
    apply_lenient_string_list(table, "pytest_plugins", "plugin names", |v| {
        config.pytest_plugins = v;
    });
    apply_lenient_string_list(table, "ignore", "ignore patterns", |v| {
        config.ignore = v;
    });
    apply_lenient_cache(config, table, repo_root);
}

fn apply_language_job_keys_strict(
    config: &mut TestSectionConfig,
    root: &toml::Table,
) -> Result<(), ConfigError> {
    if let Some(table) = root.get("python").and_then(toml::Value::as_table) {
        apply_pytest_jobs_strict(config, table)?;
    }
    if let Some(table) = root.get("rust").and_then(toml::Value::as_table) {
        apply_nextest_jobs_strict(config, table)?;
    }
    Ok(())
}

fn apply_language_job_keys_lenient(config: &mut TestSectionConfig, root: &toml::Table) {
    if let Some(table) = root.get("python").and_then(toml::Value::as_table) {
        apply_pytest_jobs_lenient(config, table);
    }
    if let Some(table) = root.get("rust").and_then(toml::Value::as_table) {
        apply_nextest_jobs_lenient(config, table);
    }
}

fn apply_pytest_jobs_strict(
    config: &mut TestSectionConfig,
    table: &toml::Table,
) -> Result<(), ConfigError> {
    if let Some(v) = table.get("num_jobs_pytest") {
        let val = parse_positive_usize(v, "num_jobs_pytest")?;
        config.num_jobs_pytest = val;
        config.num_jobs_pytest_explicit = Some(val);
    }
    Ok(())
}

fn apply_nextest_jobs_strict(
    config: &mut TestSectionConfig,
    table: &toml::Table,
) -> Result<(), ConfigError> {
    if let Some(key) = nextest_jobs_key(table) {
        let val = parse_positive_usize(&table[key], key)?;
        config.num_jobs_nextest = val;
        config.num_jobs_nextest_explicit = Some(val);
    }
    Ok(())
}

fn apply_pytest_jobs_lenient(config: &mut TestSectionConfig, table: &toml::Table) {
    apply_lenient_positive_usize(table, "num_jobs_pytest", &mut config.num_jobs_pytest);
    if table.contains_key("num_jobs_pytest") {
        config.num_jobs_pytest_explicit = Some(config.num_jobs_pytest);
    }
}

fn apply_nextest_jobs_lenient(config: &mut TestSectionConfig, table: &toml::Table) {
    if let Some(key) = nextest_jobs_key(table) {
        apply_lenient_positive_usize(table, key, &mut config.num_jobs_nextest);
        config.num_jobs_nextest_explicit = Some(config.num_jobs_nextest);
    }
}

fn apply_lenient_cache(
    config: &mut TestSectionConfig,
    table: &toml::Table,
    repo_root: Option<&std::path::Path>,
) {
    if let Some(v) = table.get("cache").and_then(|v| v.as_table()) {
        match crate::test_cache_policy::TestCachePolicy::parse_table(v, repo_root) {
            Ok(policy) => config.cache_policy = policy,
            Err(err) => eprintln!("Error: {err}"),
        }
    }
}
