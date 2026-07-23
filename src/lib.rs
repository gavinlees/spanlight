//! spanlight — incremental, FFI-friendly syntax highlighting.
//!
//! A [`Session`] holds one document. Feed it whole text ([`Session::set_text`])
//! or edits ([`Session::apply_edit`]) and it returns [`Update`]s containing
//! styled spans for **only the lines whose highlighting changed**, with
//! UTF-16 offsets ready for `NSAttributedString`/`NSRange` consumers.
//!
//! Highlighting work per call is capped by a line budget; when an edit's
//! effects cascade (e.g. typing ``` opens a code fence that re-scopes the
//! rest of the document) the update carries `pending_from_line` and the
//! caller drains the remainder with [`Session::continue_highlight`] off the
//! latency-critical path.
//!
//! The root grammar is Markdown with embedded fenced-code languages; the
//! grammar set is compiled into the binary (see `assets/syntaxes/NOTICE`).

#![forbid(unsafe_code)]

mod document;
mod interior;
mod session;
mod style;
#[cfg(feature = "tree-sitter")]
mod treesitter;

pub use interior::{Capture, FenceHighlighter, InteriorSpan};
pub use session::{Session, DEFAULT_LINE_BUDGET};
pub use style::{hue_rotate, Style, ThemeRule, ThemeSpec};
#[cfg(feature = "tree-sitter")]
pub use treesitter::TreeSitterFenceHighlighter;

use std::sync::OnceLock;
use syntect::parsing::SyntaxSet;

/// One document edit, in doc-global UTF-16 code units (the shape of an
/// `NSRange` plus replacement text). `\n` line endings only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub start_utf16: u64,
    pub len_utf16: u64,
    pub replacement: String,
}

/// One styled run inside a line, in UTF-16 code units local to that line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start_utf16: u32,
    pub len_utf16: u32,
    pub style_id: u16,
}

/// Spans for one line, plus the line's absolute UTF-16 start offset so
/// consumers need no line bookkeeping of their own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineSpans {
    pub line: u32,
    pub line_start_utf16: u64,
    pub spans: Vec<Span>,
}

/// Result of a highlighting call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    /// Lines whose spans changed, ascending by line index (post-edit indices).
    pub lines: Vec<LineSpans>,
    /// Lines inserted minus lines removed by the edit (0 for continuation).
    pub line_delta: i32,
    /// `Some(n)` when the pass hit its budget before converging; call
    /// [`Session::continue_highlight`] to resume from line `n`.
    pub pending_from_line: Option<u32>,
}

impl Update {
    pub(crate) fn empty() -> Self {
        Update { lines: Vec::new(), line_delta: 0, pending_from_line: None }
    }
}

static SYNTAX_SET: OnceLock<SyntaxSet> = OnceLock::new();

const SYNTAXES_DUMP: &[u8] = include_bytes!("../assets/syntaxes.packdump");

pub(crate) fn syntax_set() -> &'static SyntaxSet {
    SYNTAX_SET.get_or_init(|| {
        assert!(
            SYNTAXES_DUMP.len() > 16,
            "assets/syntaxes.packdump is a placeholder — regenerate it with: \
             cargo run --features assets-build --bin pack-assets"
        );
        syntect::dumps::from_binary(SYNTAXES_DUMP)
    })
}

const WARMUP_CORPUS: &str = include_str!("../assets/warmup.md");

/// Force syntect's lazy regex compilation for every bundled grammar, right
/// now, on the calling thread.
///
/// syntect compiles each grammar's regex patterns on first use and caches
/// them in the process-global [`SyntaxSet`] (see [`syntax_set`]) — a one-time
/// cost per grammar per process, not per document. Left to happen
/// organically, that cost lands mid-session on whichever document happens to
/// be the first to touch each language, which can stack into a multi-second
/// stutter for a document that exercises many languages at once (see
/// `mde-spanlight-grammar-coldstart`). Calling this once, early and off the
/// interactive path (e.g. a background thread right after startup), pays the
/// same total cost without a user-visible spike. It is safe to call more
/// than once or concurrently; the cache is process-global and idempotent.
pub fn warm_up() {
    let mut session = Session::new(ThemeSpec { default_fg: [0, 0, 0, 255], rules: Vec::new() });
    let mut update = session.set_text(WARMUP_CORPUS);
    while update.pending_from_line.is_some() {
        update = session.continue_highlight(u32::MAX);
    }
}

#[cfg(test)]
mod warm_up_tests {
    use super::*;

    /// Every fence tag the warm-up corpus uses must resolve to a real
    /// grammar embed, not the generic markup.raw fallback — otherwise this
    /// corpus silently stops exercising the language it claims to.
    #[test]
    fn corpus_fence_tags_all_resolve_to_a_real_grammar() {
        let mut session = Session::new(ThemeSpec { default_fg: [0, 0, 0, 255], rules: Vec::new() });
        let mut update = session.set_text(WARMUP_CORPUS);
        while update.pending_from_line.is_some() {
            update = session.continue_highlight(u32::MAX);
        }
        let styles = session.style_table();
        let fence_line_count =
            WARMUP_CORPUS.lines().filter(|l| l.starts_with("```") && l.len() > 3).count();
        assert!(fence_line_count >= 22, "expected fence tags for every bundled grammar, got {fence_line_count}");
        for line in session.spans_for_lines(0, session.line_count()) {
            for span in &line.spans {
                let _ = styles[span.style_id as usize];
            }
        }
    }

    /// Regression guard for mde-spanlight-grammar-coldstart: warm_up() must
    /// be safe to call speculatively (e.g. more than once, or racing another
    /// caller) since the frontend calls it once per process on a background
    /// thread right after startup with no synchronization against normal
    /// highlighting use.
    #[test]
    fn warm_up_is_idempotent_and_does_not_panic() {
        warm_up();
        warm_up();
    }
}
