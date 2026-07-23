//! T1 spike: a tree-sitter-backed [`FenceHighlighter`] for `rust`/`rs`
//! fences. See `docs/plans/mde-hl-ts-infra-spike/plan.md` (MDEditor repo)
//! for the pinned capture-mapping table this module implements.

use std::sync::OnceLock;

use tree_sitter_highlight::{HighlightConfiguration, HighlightEvent, Highlighter};

use crate::interior::{Capture, FenceHighlighter, InteriorSpan};

/// Highlight names recognized from tree-sitter-rust's `HIGHLIGHTS_QUERY`,
/// parallel to [`CAPTURES`]. Order is arbitrary (`configure` does
/// dotted-prefix best-match, not positional lookup) but must stay in lockstep
/// with `CAPTURES`.
const RECOGNIZED_NAMES: &[&str] = &[
    "keyword",
    "function.method",
    "function.macro",
    "function",
    "type.builtin",
    "constructor",
    "type",
    "string.special",
    "string",
    "number",
    "constant.builtin",
    "constant",
    "comment",
    "attribute",
    "field",
    "property",
    "variable.parameter",
    "operator",
    "punctuation.bracket",
    "punctuation.delimiter",
    "punctuation",
];

const CAPTURES: &[Capture] = &[
    Capture::Keyword,
    Capture::Function,
    Capture::Function,
    Capture::Function,
    Capture::Type,
    Capture::Type,
    Capture::Type,
    Capture::String,
    Capture::String,
    Capture::Number,
    Capture::Constant,
    Capture::Constant,
    Capture::Comment,
    Capture::Property,
    Capture::Property,
    Capture::Property,
    Capture::Parameter,
    Capture::Operator,
    Capture::Punctuation,
    Capture::Punctuation,
    Capture::Punctuation,
];

fn rust_config() -> &'static HighlightConfiguration {
    static CONFIG: OnceLock<HighlightConfiguration> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let mut config = HighlightConfiguration::new(
            tree_sitter_rust::LANGUAGE.into(),
            "rust",
            tree_sitter_rust::HIGHLIGHTS_QUERY,
            tree_sitter_rust::INJECTIONS_QUERY,
            "",
        )
        .expect("tree-sitter-rust's bundled highlights query is well-formed");
        config.configure(RECOGNIZED_NAMES);
        config
    })
}

/// Routes `rust`/`rs` fence interiors through tree-sitter instead of
/// syntect. Every other language declines (`supports` false), leaving
/// syntect's own tokenization of that fence untouched.
pub struct TreeSitterFenceHighlighter;

impl TreeSitterFenceHighlighter {
    pub fn new() -> Self {
        Self
    }
}

impl Default for TreeSitterFenceHighlighter {
    fn default() -> Self {
        Self::new()
    }
}

impl FenceHighlighter for TreeSitterFenceHighlighter {
    fn supports(&self, lang: &str) -> bool {
        matches!(lang, "rust" | "rs")
    }

    fn highlight(&self, lang: &str, body: &str) -> Option<Vec<InteriorSpan>> {
        if !self.supports(lang) {
            return None;
        }

        let config = rust_config();
        let mut highlighter = Highlighter::new();
        let events = highlighter
            .highlight(config, body.as_bytes(), None, |_| None)
            .ok()?;

        let mut spans = Vec::new();
        let mut active: Vec<Capture> = Vec::new();
        for event in events {
            match event.ok()? {
                HighlightEvent::HighlightStart(h) => active.push(CAPTURES[h.0]),
                HighlightEvent::HighlightEnd => {
                    active.pop();
                }
                HighlightEvent::Source { start, end } => {
                    if end <= start {
                        continue;
                    }
                    if let Some(&capture) = active.last() {
                        spans.push(InteriorSpan {
                            start_byte: start,
                            len_bytes: end - start,
                            capture,
                        });
                    }
                }
            }
        }
        Some(spans)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNIPPET: &str = r#"/// doc comment
fn double(x: i32) -> i32 {
    // line comment
    let s = "hello";
    x * 2
}
"#;

    #[test]
    fn highlights_rust_snippet() {
        let hl = TreeSitterFenceHighlighter::new();
        let spans = hl.highlight("rust", SNIPPET).expect("rust is supported");
        assert!(!spans.is_empty());

        let has = |cap: Capture, text: &str| {
            spans.iter().any(|s| {
                s.capture == cap && &SNIPPET[s.start_byte..s.start_byte + s.len_bytes] == text
            })
        };
        assert!(has(Capture::Keyword, "fn"));
        assert!(has(Capture::Keyword, "let"));
        assert!(has(Capture::Function, "double"));
        assert!(has(Capture::Type, "i32"));
        assert!(has(Capture::String, "\"hello\""));
        assert!(has(Capture::Comment, "// line comment"));
    }

    #[test]
    fn declines_unsupported_language() {
        let hl = TreeSitterFenceHighlighter::new();
        assert!(hl.highlight("js", "const x = 1;").is_none());
        assert!(!hl.supports("js"));
    }
}
