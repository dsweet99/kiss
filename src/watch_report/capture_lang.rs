use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeMap;

thread_local! {
    static PROGRESS_LANG: Cell<Option<crate::Language>> = const { Cell::new(None) };
}

pub struct ProgressLanguageGuard;

impl ProgressLanguageGuard {
    pub fn enter(lang: crate::Language) -> Self {
        PROGRESS_LANG.set(Some(lang));
        Self
    }
}

impl Drop for ProgressLanguageGuard {
    fn drop(&mut self) {
        PROGRESS_LANG.set(None);
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WatchSuiteTotals {
    pub passed: usize,
    pub failed: usize,
    pub timed_out: usize,
    pub total_label: String,
    pub max_pass_label: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WatchNamedOutcome {
    Pass,
    Fail,
    Timeout,
}

#[derive(Default)]
pub(super) struct WatchReportCapture {
    pub(super) lines: Vec<String>,
    pub(super) totals: Option<WatchSuiteTotals>,
    pub(super) named: BTreeMap<(crate::Language, String), WatchNamedOutcome>,
    pub(super) lang_passed: [usize; 2],
    pub(super) lang_failed: [usize; 2],
    pub(super) lang_timed_out: [usize; 2],
}

pub(super) fn progress_lang() -> Option<crate::Language> {
    PROGRESS_LANG.get()
}

fn strip_trailing_duration(body: &str) -> &str {
    let Some(idx) = body.rfind(" (") else {
        return body;
    };
    if body.ends_with(')') {
        &body[..idx]
    } else {
        body
    }
}

pub(crate) fn strip_ansi(message: &str) -> Cow<'_, str> {
    if !message.contains('\x1b') {
        return Cow::Borrowed(message);
    }
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(esc) = rest.find('\x1b') {
        out.push_str(&rest[..esc]);
        rest = &rest[esc..];
        let Some(csi) = rest.strip_prefix("\x1b[") else {
            out.push('\x1b');
            rest = &rest[1..];
            continue;
        };
        match csi.find('m') {
            Some(end) => rest = &csi[end + 1..],
            None => {
                out.push('\x1b');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

pub(super) fn apply(capture: &mut WatchReportCapture, message: &str) {
    let line = strip_ansi(message.trim());
    let Some((outcome, body)) = status_body(line.as_ref()) else {
        return;
    };
    let selector = strip_trailing_duration(body);
    if let Some(count) = selector
        .strip_suffix(" selectors")
        .and_then(|n| n.parse::<usize>().ok())
    {
        if let Some(lang) = progress_lang() {
            add_count(capture, lang, outcome, count);
        }
        return;
    }
    if selector.is_empty() {
        return;
    }
    if let Some(lang) = resolve_status_lang(outcome, selector) {
        insert_named(capture, lang, selector, outcome);
    }
}

fn resolve_status_lang(outcome: WatchNamedOutcome, selector: &str) -> Option<crate::Language> {
    if let Some(lang) = progress_lang() {
        return Some(lang);
    }
    match outcome {
        WatchNamedOutcome::Fail | WatchNamedOutcome::Timeout => lang_from_selector(selector),
        WatchNamedOutcome::Pass => None,
    }
}

fn lang_from_selector(selector: &str) -> Option<crate::Language> {
    let (path, _) = crate::discovery::split_selector(selector);
    crate::Language::from_path(std::path::Path::new(path))
}

fn status_body(line: &str) -> Option<(WatchNamedOutcome, &str)> {
    let (outcome, rest) = if let Some(rest) = line.strip_prefix("PASS") {
        (WatchNamedOutcome::Pass, rest)
    } else if let Some(rest) = line.strip_prefix("TIMEOUT") {
        (WatchNamedOutcome::Timeout, rest)
    } else {
        (WatchNamedOutcome::Fail, line.strip_prefix("FAIL")?)
    };
    rest.strip_prefix(" (cached): ")
        .or_else(|| rest.strip_prefix(": "))
        .or_else(|| {
            let body = rest.strip_prefix(' ')?;
            if body.is_empty() || body.starts_with('(') {
                None
            } else {
                Some(body)
            }
        })
        .map(|body| (outcome, body))
}

fn insert_named(
    capture: &mut WatchReportCapture,
    lang: crate::Language,
    selector: &str,
    outcome: WatchNamedOutcome,
) {
    match capture.named.insert((lang, selector.to_string()), outcome) {
        None => add_count(capture, lang, outcome, 1),
        Some(old) if old != outcome => {
            dec_count(capture, lang, old);
            add_count(capture, lang, outcome, 1);
        }
        Some(_) => {}
    }
}

fn add_count(
    capture: &mut WatchReportCapture,
    lang: crate::Language,
    outcome: WatchNamedOutcome,
    count: usize,
) {
    *slot_mut(capture, lang, outcome) += count;
}

fn dec_count(capture: &mut WatchReportCapture, lang: crate::Language, outcome: WatchNamedOutcome) {
    let slot = slot_mut(capture, lang, outcome);
    *slot = slot.saturating_sub(1);
}

fn slot_mut(
    capture: &mut WatchReportCapture,
    lang: crate::Language,
    outcome: WatchNamedOutcome,
) -> &mut usize {
    let i = match lang {
        crate::Language::Python => 0,
        crate::Language::Rust => 1,
    };
    match outcome {
        WatchNamedOutcome::Pass => &mut capture.lang_passed[i],
        WatchNamedOutcome::Fail => &mut capture.lang_failed[i],
        WatchNamedOutcome::Timeout => &mut capture.lang_timed_out[i],
    }
}
