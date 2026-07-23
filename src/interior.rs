//! The fence-interior engine seam: a pluggable [`FenceHighlighter`] may own
//! specific fenced-code languages, replacing syntect's own tokenization of
//! those fence interiors with its own spans after the normal pass.
//!
//! This is an *overlay*, not a parser handoff: syntect still parses the
//! whole document (including embedding real grammars in fences it isn't
//! asked to give up), and when no highlighter is installed the overlay is
//! the identity — byte-for-byte the same output as before this module
//! existed. See `docs/plans/mde-hl-ts-engine-seam/plan.md` (MDEditor repo)
//! for the design rationale.

/// A closed vocabulary of token kinds a [`FenceHighlighter`] can report.
/// Each variant maps to a synthetic TextMate scope (see [`Capture::scope`])
/// so existing [`crate::ThemeSpec`] rules apply unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capture {
    Keyword,
    Function,
    Type,
    String,
    Number,
    Constant,
    Comment,
    Property,
    Parameter,
    Operator,
    Punctuation,
    /// No scope: takes the default foreground, still monospace.
    Other,
}

impl Capture {
    /// The synthetic TextMate scope this capture maps to, pinned by the T0
    /// design doc. `None` for [`Capture::Other`] (default fg, no rule
    /// matches). Callers push this on top of a `markup.raw.code-fence` base
    /// so the monospace-detection prefix check in `style_id_for` fires.
    pub fn scope(self) -> Option<&'static str> {
        match self {
            Capture::Keyword => Some("keyword"),
            Capture::Function => Some("entity.name.function"),
            Capture::Type => Some("entity.name.type"),
            Capture::String => Some("string"),
            Capture::Number => Some("constant.numeric"),
            Capture::Constant => Some("constant.language"),
            Capture::Comment => Some("comment"),
            Capture::Property => Some("entity.other.attribute-name"),
            Capture::Parameter => Some("variable.parameter"),
            Capture::Operator => Some("keyword.operator"),
            Capture::Punctuation => Some("punctuation.separator"),
            Capture::Other => None,
        }
    }
}

/// One tokenized span inside a fence interior, byte-addressed into the
/// `body` passed to [`FenceHighlighter::highlight`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InteriorSpan {
    pub start_byte: usize,
    pub len_bytes: usize,
    pub capture: Capture,
}

/// A pluggable tokenizer for fenced-code interiors. Installed on a
/// [`crate::Session`] via `set_fence_highlighter`; `None` (the default)
/// leaves every fence to syntect exactly as before this seam existed.
pub trait FenceHighlighter: Send + Sync {
    /// Whether this highlighter owns fences tagged with `lang` (the fence's
    /// info-string, lowercased and trimmed to its first word).
    fn supports(&self, lang: &str) -> bool;

    /// Tokenize a fence interior. `body` is the fence's interior lines
    /// (opening/closing delimiter lines excluded), joined with `\n`.
    /// Returned spans are byte-addressed into `body`; bytes not covered by
    /// any span take the default style. `None` declines — the fence falls
    /// back to syntect's own output for that language.
    fn highlight(&self, lang: &str, body: &str) -> Option<Vec<InteriorSpan>>;
}
