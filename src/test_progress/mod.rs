mod heartbeat;
pub use heartbeat::{ProgressWatchdog, emit_progress};

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn work_type_line_updates_stored_status() {
        let _guard = heartbeat::work_status_test_guard();
        heartbeat::set_work_status("working");
        emit_progress("kiss test: Running nextest");
        assert_eq!(heartbeat::current_work_status(), "Running nextest");
        emit_progress("PASS: tests/a.py::test_a (0.01s)");
        assert_eq!(heartbeat::current_work_status(), "Running nextest");
    }

    #[test]
    fn any_printed_line_resets_stage_heartbeat() {
        heartbeat::note_progress();
        std::thread::sleep(Duration::from_millis(5));
        let before = heartbeat::last_emit_age();
        emit_progress("PASS: tests/a.py::test_a (0.01s)");
        let after_pass = heartbeat::last_emit_age();
        assert!(
            after_pass < before,
            "PASS: must refresh the stage watchdog: before={before:?} after={after_pass:?}"
        );
        emit_progress("TIMEOUT: tests/c.py::test_c (1.00s)");
        assert!(heartbeat::last_emit_age() < Duration::from_millis(5));
    }
}
