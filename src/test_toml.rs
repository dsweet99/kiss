use crate::config::{ConfigError, check_unknown_keys};

const TEST_SECTION_KEYS: &[&str] = &[
    "main_branch",
    "num_jobs",
    "watch_settle_seconds",
    "pytest_plugins",
    "ignore",
    "orphan_detection",
    "max_unit_test_seconds",
    "cache",
];

const RETIRED_TEST_SECTION_KEYS: &[&str] = &["test_coverage_threshold", "test_coverage_scope"];

pub(crate) fn check_test_section_keys(table: &toml::Table) -> Result<(), ConfigError> {
    let (retired, current): (toml::Table, toml::Table) = table
        .clone()
        .into_iter()
        .partition(|(key, _)| RETIRED_TEST_SECTION_KEYS.contains(&key.as_str()));
    check_unknown_keys(&current, TEST_SECTION_KEYS, "test")?;
    warn_retired_keys_once(&retired);
    Ok(())
}

fn retired_key_warning(retired: &toml::Table) -> Option<String> {
    let names: Vec<&str> = retired.keys().map(String::as_str).collect();
    (!names.is_empty()).then(|| {
        format!(
            "Warning: [test] {} no longer has any effect; remove from .kissconfig",
            names.join(", ")
        )
    })
}

fn warn_retired_keys_once(retired: &toml::Table) {
    static WARNED: std::sync::Once = std::sync::Once::new();
    if let Some(warning) = retired_key_warning(retired) {
        WARNED.call_once(|| eprintln!("{warning}"));
    }
}

pub(crate) fn try_get_max_num_tests(table: &toml::Table) -> Result<Option<usize>, ConfigError> {
    let Some(value) = table.get("max_num_tests") else {
        return Ok(None);
    };
    let Some(n) = value.as_integer() else {
        return Err(ConfigError::InvalidValue {
            key: "max_num_tests".into(),
            message: format!("expected nonnegative integer, got {}", value.type_str()),
        });
    };
    usize::try_from(n)
        .map(Some)
        .map_err(|_| ConfigError::InvalidValue {
            key: "max_num_tests".into(),
            message: format!("expected nonnegative integer, got {n}"),
        })
}

pub(crate) fn nextest_jobs_key(table: &toml::Table) -> Option<&'static str> {
    ["num_jobs_nextest", "num_jobs_llvm_cov"]
        .into_iter()
        .find(|key| table.contains_key(*key))
}

pub(crate) fn parse_positive_usize(value: &toml::Value, key: &str) -> Result<usize, ConfigError> {
    let n = value
        .as_integer()
        .ok_or_else(|| ConfigError::InvalidValue {
            key: key.into(),
            message: "expected a positive integer".into(),
        })?;
    usize::try_from(n)
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| ConfigError::InvalidValue {
            key: key.into(),
            message: "expected a positive integer".into(),
        })
}

#[cfg(test)]
mod tests {
    use super::{TEST_SECTION_KEYS, check_test_section_keys, retired_key_warning};

    #[test]
    fn test_section_keys_cover_gate_and_runtime() {
        assert!(!TEST_SECTION_KEYS.contains(&"test_coverage_threshold"));
        assert!(TEST_SECTION_KEYS.contains(&"orphan_detection"));
        assert!(TEST_SECTION_KEYS.contains(&"num_jobs"));
        assert!(!TEST_SECTION_KEYS.contains(&"num_jobs_pytest"));
        assert!(!TEST_SECTION_KEYS.contains(&"num_jobs_nextest"));
        assert!(!TEST_SECTION_KEYS.contains(&"num_jobs_llvm_cov"));
        assert!(TEST_SECTION_KEYS.contains(&"max_unit_test_seconds"));
        assert!(TEST_SECTION_KEYS.contains(&"cache"));
    }

    #[test]
    fn retired_keys_load_and_produce_a_warning_naming_each_key() {
        let table: toml::Table =
            "test_coverage_threshold = 75\ntest_coverage_scope = \"by_file\"\nnum_jobs = 2\n"
                .parse()
                .unwrap();
        assert!(check_test_section_keys(&table).is_ok());
        let retired: toml::Table = "test_coverage_threshold = 75\ntest_coverage_scope = \"x\"\n"
            .parse()
            .unwrap();
        let warning = retired_key_warning(&retired).unwrap();
        assert!(warning.contains("test_coverage_threshold"), "{warning}");
        assert!(warning.contains("test_coverage_scope"), "{warning}");
        assert!(retired_key_warning(&toml::Table::new()).is_none());
    }

    #[test]
    fn unknown_keys_are_still_rejected_next_to_retired_keys() {
        let table: toml::Table = "test_coverage_threshold = 75\nno_such_key = 1\n"
            .parse()
            .unwrap();
        assert!(check_test_section_keys(&table).is_err());
    }
}
