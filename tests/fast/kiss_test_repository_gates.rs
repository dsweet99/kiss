use std::path::Path;
use std::process::Command;

use crate::common::{preserve_toolchain_homes, scrub_parent_build_env};

const MANIFEST: &str =
    "[package]\nname = \"gates\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[workspace]\n";

const LIB: &str = r#"pub fn used() -> u32 { 1 }
pub fn unreferenced_orphan() -> u32 { 2 }
#[cfg(target_os = "no_such_os")]
mod gated_module;
#[cfg(test)]
mod tests {
    #[test]
    fn uses_used() { assert_eq!(super::used(), 1); }
}
"#;

const GATED_FILE: &str = "#![cfg(target_os = \"no_such_os\")]\n#[test]\nfn in_gated_file() {}\n";
const GATED_MODULE: &str = "#[test]\nfn in_gated_module() {}\n";

fn git(root: &Path, args: &[&str]) {
    let status = kiss::scrubbed_git_command(root)
        .args(args)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?} failed");
}

fn fixture(kissconfig: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("tests")).unwrap();
    std::fs::write(root.join("Cargo.toml"), MANIFEST).unwrap();
    std::fs::write(root.join(".gitignore"), "target\n.kiss\n").unwrap();
    std::fs::write(root.join(".kissconfig"), kissconfig).unwrap();
    std::fs::write(root.join("src/lib.rs"), LIB).unwrap();
    std::fs::write(root.join("src/gated_module.rs"), GATED_MODULE).unwrap();
    std::fs::write(root.join("tests/gated_file.rs"), GATED_FILE).unwrap();
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(
        root,
        &[
            "-c",
            "user.name=kiss",
            "-c",
            "user.email=kiss@example.com",
            "commit",
            "-qm",
            "fixture",
        ],
    );
    tmp
}

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn kiss_test(root: &Path) -> Run {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kiss"));
    scrub_parent_build_env(&mut command);
    preserve_toolchain_homes(&mut command);
    let output = command
        .args(["test", "--lang", "rust"])
        .current_dir(root)
        .output()
        .expect("run kiss test");
    Run {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

#[test]
fn orphan_gate_fails_a_passing_run_and_platform_gated_tests_are_not_requested() {
    let repo = fixture("[test]\norphan_detection = true\n[rust]\nmax_num_tests = 50\n");
    let run = kiss_test(repo.path());
    assert_eq!(run.code, Some(1), "{}\n{}", run.stdout, run.stderr);
    assert!(
        run.stdout
            .contains("VIOLATION:orphan:src/lib.rs:2:unreferenced_orphan:"),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("1 passed"), "{}", run.stdout);
    assert!(!run.stdout.contains("no result"), "{}", run.stdout);
    assert!(!run.stderr.contains("no result"), "{}", run.stderr);
}

#[test]
fn disabled_orphan_gate_and_ample_test_limit_pass() {
    let repo = fixture("[test]\norphan_detection = false\n[rust]\nmax_num_tests = 50\n");
    let run = kiss_test(repo.path());
    assert_eq!(run.code, Some(0), "{}\n{}", run.stdout, run.stderr);
    assert!(!run.stdout.contains("VIOLATION"), "{}", run.stdout);
}

#[test]
fn test_count_gate_fails_a_passing_run_over_the_limit() {
    let repo = fixture("[test]\norphan_detection = false\n[rust]\nmax_num_tests = 0\n");
    let run = kiss_test(repo.path());
    assert_eq!(run.code, Some(1), "{}\n{}", run.stdout, run.stderr);
    assert!(
        run.stdout.contains("VIOLATION:max_num_tests:"),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout.contains("exceeds max_num_tests=0"),
        "{}",
        run.stdout
    );
}
