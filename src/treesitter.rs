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

    /// T1 spike measurement: tokenizing the `test_languages.md` rust fence
    /// via tree-sitter vs syntect's own line-by-line parse with the same
    /// bundled grammar set spanlight ships, isolated from `Session`
    /// overhead. `cargo test --release --features tree-sitter -- --nocapture
    /// perf_rust_fence_vs_syntect` to see the printed numbers.
    #[test]
    fn perf_rust_fence_vs_syntect() {
        use syntect::easy::HighlightLines;
        use syntect::highlighting::Theme;
        use syntect::parsing::Scope;

        const ITERS: usize = 2000;
        const FENCE_BODY: &str = "use std::collections::HashMap;\n\nfn main() {\n    let mut scores = HashMap::new();\n    scores.insert(String::from(\"Blue\"), 10);\n    scores.insert(String::from(\"Yellow\"), 50);\n\n    for (team, score) in &scores {\n        println!(\"{}: {}\", team, score);\n    }\n\n    let team_name = String::from(\"Blue\");\n    let score = scores.get(&team_name).copied().unwrap_or(0);\n}\n";

        let ss = crate::syntax_set();
        let syntax = ss
            .find_syntax_by_scope(Scope::new("source.rust").expect("static scope"))
            .expect("Rust grammar missing from embedded syntax set");
        let theme = Theme::default();
        // Warm up: first touch lazily compiles the grammar's regexes.
        HighlightLines::new(syntax, &theme)
            .highlight_line(FENCE_BODY.lines().next().unwrap(), ss)
            .unwrap();

        let syntect_elapsed = {
            let start = std::time::Instant::now();
            for _ in 0..ITERS {
                let mut hl = HighlightLines::new(syntax, &theme);
                for line in FENCE_BODY.lines() {
                    std::hint::black_box(hl.highlight_line(line, ss).unwrap());
                }
            }
            start.elapsed() / ITERS as u32
        };

        let ts = TreeSitterFenceHighlighter::new();
        std::hint::black_box(ts.highlight("rust", FENCE_BODY)); // warm up
        let tree_sitter_elapsed = {
            let start = std::time::Instant::now();
            for _ in 0..ITERS {
                std::hint::black_box(ts.highlight("rust", FENCE_BODY));
            }
            start.elapsed() / ITERS as u32
        };

        println!(
            "syntect:     {syntect_elapsed:?} per pass ({} lines, avg over {ITERS})",
            FENCE_BODY.lines().count()
        );
        println!(
            "tree-sitter: {tree_sitter_elapsed:?} per pass ({} lines, avg over {ITERS})",
            FENCE_BODY.lines().count()
        );
        println!(
            "ratio (syntect / tree-sitter): {:.2}x",
            syntect_elapsed.as_secs_f64() / tree_sitter_elapsed.as_secs_f64()
        );
    }
}
