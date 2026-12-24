//! Opt-in byte audit for the PUBLIC fixture sentence only. Never logs arbitrary input.
use omnipanel_app_core::RequestId;
pub const SENTENCE: &str = "请连续执行两条夹具命令";
pub const FILE: &str = include_str!("../../../scripts/gui-round14-prompt.txt");
#[derive(Debug, PartialEq, Eq)]
pub struct Audit {
    pub chars: usize,
    pub bytes: usize,
    pub exact: bool,
    pub public_hex: Option<String>,
    pub public_codepoints: Option<String>,
}
pub fn inspect(text: &str) -> Audit {
    let chars = text.chars().count();
    let safe = chars <= 24
        && text
            .chars()
            .all(|c| SENTENCE.contains(c) || matches!(c, '\r' | '\n' | ' '));
    Audit {
        chars,
        bytes: text.len(),
        exact: text == SENTENCE,
        public_hex: safe.then(|| text.bytes().map(|b| format!("{b:02x}")).collect()),
        public_codepoints: safe.then(|| {
            text.chars()
                .map(|c| format!("U+{:04X}", c as u32))
                .collect::<Vec<_>>()
                .join(",")
        }),
    }
}
pub fn trace(stage: &str, tab: &str, mode: &str, text: &str, request: Option<RequestId>) {
    if std::env::var_os("OMNIPANEL_NATIVE_FIXTURE_INPUT_TRACE").is_none() {
        return;
    }
    let a = inspect(text);
    eprintln!(
        "[fixture-input-audit] stage={stage} tab={tab} mode={mode} request={request:?} chars={} bytes={} exact_standalone={} public_hex={} public_codepoints={}",
        a.chars,
        a.bytes,
        a.exact,
        a.public_hex.as_deref().unwrap_or("<omitted>"),
        a.public_codepoints.as_deref().unwrap_or("<omitted>")
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_modes_use_the_same_exact_file_first_line_without_mutating_it() {
        let clipboard = FILE.lines().next().unwrap();
        assert_eq!(clipboard, SENTENCE);
        for mode in ["interactive", "external"] {
            let value = if mode == "interactive" {
                omnipanel_app_core::apply_paste_to_line("", clipboard)
            } else {
                clipboard.replace('\n', " ").replace('\r', " ")
            };
            let a = inspect(&value);
            assert!(a.exact, "{mode}");
            assert_eq!((a.chars, a.bytes), (11, 33));
            assert_eq!(a.public_hex, inspect(clipboard).public_hex);
        }
        let wrong = "请连续执行两条夹具命请";
        assert!(!inspect(wrong).exact);
        assert_ne!(inspect(wrong).public_hex, inspect(SENTENCE).public_hex);
        assert_eq!(
            omnipanel_app_core::ai::command_from_prompt(wrong),
            format!("echo {wrong}")
        );
        assert!(inspect("not-a-public-fixture-or-secret")
            .public_hex
            .is_none());
    }
}
