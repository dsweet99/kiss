use crate::test_cache_policy::TestCachePolicy;

#[derive(Debug, Clone)]
pub struct TestSectionConfig {
    pub main_branch: Option<String>,
    pub num_jobs: usize,
    pub num_jobs_pytest: usize,
    pub num_jobs_pytest_explicit: Option<usize>,
    pub num_jobs_nextest: usize,
    pub num_jobs_nextest_explicit: Option<usize>,
    pub pytest_plugins: Vec<String>,
    pub ignore: Vec<String>,
    pub cache_policy: TestCachePolicy,
}

impl Default for TestSectionConfig {
    fn default() -> Self {
        Self {
            main_branch: None,
            num_jobs: crate::defaults::gate::NUM_JOBS,
            num_jobs_pytest: crate::defaults::gate::NUM_JOBS_PYTEST,
            num_jobs_pytest_explicit: None,
            num_jobs_nextest: crate::defaults::gate::NUM_JOBS_NEXTEST,
            num_jobs_nextest_explicit: None,
            pytest_plugins: Vec::new(),
            ignore: Vec::new(),
            cache_policy: TestCachePolicy::default(),
        }
    }
}

pub fn pytest_plugin_cli_args(plugins: &[String]) -> Vec<String> {
    let mut args = Vec::with_capacity(plugins.len().saturating_mul(2));
    for plugin in plugins {
        let name = plugin.trim();
        if name.is_empty() {
            continue;
        }
        args.push("-p".to_string());
        args.push(name.to_string());
    }
    args
}

pub fn effective_python_pytest_args(plugins: &[String], extra: &[String]) -> Vec<String> {
    let mut args = pytest_plugin_cli_args(plugins);
    args.extend(extra.iter().cloned());
    args
}

impl TestSectionConfig {
    pub fn pytest_plugin_cli_args(&self) -> Vec<String> {
        pytest_plugin_cli_args(&self.pytest_plugins)
    }

    #[must_use]
    pub fn python_parallel_cap(&self) -> usize {
        self.num_jobs_pytest_explicit
            .unwrap_or(self.num_jobs)
            .max(1)
    }

    #[must_use]
    pub fn command_jobs(&self) -> usize {
        self.num_jobs.max(1)
    }

    #[must_use]
    pub fn merged_ignore(&self, cli_ignore: &[String]) -> Vec<String> {
        let mut ignore = self.ignore.clone();
        ignore.extend(cli_ignore.iter().cloned());
        crate::discovery::merge_check_ignore_prefixes(&ignore)
    }
}

#[cfg(test)]
#[path = "test_section_config_test.rs"]
mod tests;
