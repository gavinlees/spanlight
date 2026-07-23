//! Incremental highlighting session: per-line state cache, edit splicing,
//! budgeted re-highlighting with convergence detection.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use syntect::highlighting::{FontStyle, Highlighter, Theme};
use syntect::parsing::{ParseState, Scope, ScopeStack, ScopeStackOp, SyntaxReference};

use crate::document::Document;
use crate::interior::FenceHighlighter;
use crate::style::{build_theme, Style, ThemeSpec};
use crate::{syntax_set, Edit, LineSpans, Span, Update};

/// Default maximum number of lines re-highlighted per synchronous call.
/// Keeps worst-case keystrokes (fence toggles re-scoping prose below them,
/// ~55µs/line on desktop) within a low-single-digit-millisecond bound; the
/// remainder is drained via [`Session::continue_highlight`]. Tune per device
/// with [`Session::set_line_budget`].
pub const DEFAULT_LINE_BUDGET: u32 = 48;

/// Cached state for one line. `entry_*` is the parser state *before* the
/// line; the exit state of line `i` is the entry state of line `i + 1`.
#[derive(Debug, Clone)]
struct LineCache {
    entry_parse: ParseState,
    entry_stack: ScopeStack,
    /// False until the line has been reached by a highlight pass (or for
    /// lines freshly created by a splice). Invalid entries can never satisfy
    /// the convergence check.
    entry_valid: bool,
    spans: Vec<Span>,
}

impl LineCache {
    fn fresh(syntax: &SyntaxReference, valid: bool) -> Self {
        LineCache {
            entry_parse: ParseState::new(syntax),
            entry_stack: ScopeStack::new(),
            entry_valid: valid,
            spans: Vec::new(),
        }
    }
}

type StyleKey = (u32, u8, bool); // packed fg, font-style bits, monospace

pub struct Session {
    doc: Document,
    cache: Vec<LineCache>,
    theme: Theme,
    default_fg: [u8; 4],
    /// Scope stack → style id memo (cleared on theme change).
    memo: HashMap<Vec<Scope>, u16>,
    /// Resolved style → style id (dedup for the table).
    keys: HashMap<StyleKey, u16>,
    table: Vec<Style>,
    /// Next line needing highlighting, if a pass is incomplete.
    dirty_from: Option<u32>,
    /// Convergence may only stop the pass after this line has been processed
    /// (last line known-dirtied by splices since the pass began).
    dirty_until: u32,
    /// Lines processed by the most recent pass (diagnostics/benchmarks).
    last_pass_processed: u32,
    /// Per-call line cap for set_text/apply_edit/set_theme passes.
    line_budget: u32,
    syntax: &'static SyntaxReference,
    /// Owns specific fenced-code languages, overlaying its own spans on top
    /// of syntect's after the normal pass. `None` (the default) leaves every
    /// fence to syntect — byte-identical to a build with no seam at all.
    fence_highlighter: Option<Arc<dyn FenceHighlighter>>,
}

impl Session {
    /// A session over an empty document; call [`set_text`](Self::set_text)
    /// to load content. The root grammar is Markdown.
    pub fn new(theme: ThemeSpec) -> Self {
        let syntax = syntax_set()
            .find_syntax_by_scope(Scope::new("text.html.markdown").expect("static scope"))
            .expect("Markdown grammar missing from embedded syntax set");
        let default_fg = theme.default_fg;
        let mut session = Session {
            doc: Document::new(""),
            cache: vec![LineCache::fresh(syntax, true)],
            theme: build_theme(&theme),
            default_fg,
            memo: HashMap::new(),
            keys: HashMap::new(),
            table: Vec::new(),
            dirty_from: None,
            dirty_until: 0,
            last_pass_processed: 0,
            line_budget: DEFAULT_LINE_BUDGET,
            syntax,
            fence_highlighter: None,
        };
        session.reset_style_table();
        session
    }

    /// Install (or clear, with `None`) the fence-interior overlay engine.
    /// Fences whose language `supports()` returns true have their interior
    /// spans replaced by the highlighter's output; every other fence is
    /// untouched. Takes effect on the next pass — call after this to force
    /// immediate re-styling of currently-cached fences.
    pub fn set_fence_highlighter(&mut self, highlighter: Option<Arc<dyn FenceHighlighter>>) {
        self.fence_highlighter = highlighter;
    }

    /// Replace the whole document. Budgeted like every pass; drain any
    /// `pending_from_line` with [`continue_highlight`](Self::continue_highlight).
    pub fn set_text(&mut self, text: &str) -> Update {
        self.doc = Document::new(text);
        let n = self.doc.lines.len();
        self.cache = (0..n).map(|i| LineCache::fresh(self.syntax, i == 0)).collect();
        self.dirty_from = Some(0);
        self.dirty_until = (n - 1) as u32;
        self.run(self.line_budget as usize)
    }

    /// Apply one edit and re-highlight its locality.
    pub fn apply_edit(&mut self, edit: Edit) -> Update {
        let outcome = self.doc.splice(&edit);
        let first = outcome.first_line;
        let removed_last = (first as i64 + (outcome.new_line_count as i64 - outcome.line_delta as i64) - 1) as u32;

        // Splice the cache identically: the first line keeps its entry state
        // (an edit never changes the state a line *starts* in); lines created
        // by the splice start invalid.
        debug_assert!(outcome.new_line_count >= 1, "document splice never empties the region");
        let mut new_entries = Vec::with_capacity(outcome.new_line_count);
        for i in 0..outcome.new_line_count {
            if i == 0 {
                let mut c = self.cache[first].clone();
                c.spans = Vec::new();
                new_entries.push(c);
            } else {
                new_entries.push(LineCache::fresh(self.syntax, false));
            }
        }
        let splice_end = (removed_last as usize).min(self.cache.len() - 1);
        self.cache.splice(first..=splice_end, new_entries);
        debug_assert_eq!(self.cache.len(), self.doc.lines.len());

        // Merge with any pending frontier, shifting it past the edit.
        let mut frontier = self.dirty_from;
        if let Some(f) = frontier {
            if f > removed_last {
                frontier = Some((f as i64 + outcome.line_delta as i64).max(0) as u32);
            }
        }
        if self.dirty_until > removed_last {
            self.dirty_until = (self.dirty_until as i64 + outcome.line_delta as i64).max(0) as u32;
        }
        let last_spliced = (first + outcome.new_line_count) as u32 - 1;
        self.dirty_until = self.dirty_until.max(last_spliced);
        self.dirty_from = Some(match frontier {
            Some(f) => f.min(first as u32),
            None => first as u32,
        });

        // An edit landing inside an owned fence must not let convergence
        // stop the pass partway through it — the overlay only re-runs once
        // a pass's window covers the fence's whole interior (see `run`).
        if let Some(hl) = &self.fence_highlighter {
            let edited_first = first as u32;
            for fence in find_fences(&self.doc) {
                if fence.interior_first > fence.interior_last || !hl.supports(&fence.lang) {
                    continue;
                }
                let f_first = fence.interior_first as u32;
                let f_last = fence.interior_last as u32;
                if edited_first <= f_last && last_spliced >= f_first {
                    self.dirty_until = self.dirty_until.max(f_last);
                }
            }
        }

        let mut update = self.run(self.line_budget as usize);
        update.line_delta = outcome.line_delta;
        update
    }

    /// Resume an incomplete pass; `max_lines` caps this call's work.
    pub fn continue_highlight(&mut self, max_lines: u32) -> Update {
        self.run(max_lines.max(1) as usize)
    }

    /// Cap the lines re-highlighted per synchronous pass (`set_text`,
    /// `apply_edit`, `set_theme`). The default ([`DEFAULT_LINE_BUDGET`])
    /// suits desktop; tune down on slower devices — worst-case keystroke
    /// latency ≈ budget × per-line cost (~55µs desktop, see benches).
    pub fn set_line_budget(&mut self, lines: u32) {
        self.line_budget = lines.max(1);
    }

    /// Re-style the whole document with a new theme. Style ids are
    /// invalidated: re-fetch [`style_table`](Self::style_table).
    pub fn set_theme(&mut self, theme: ThemeSpec) -> Update {
        self.default_fg = theme.default_fg;
        self.theme = build_theme(&theme);
        self.reset_style_table();
        for c in &mut self.cache {
            c.spans = Vec::new(); // force re-emission under new style ids
        }
        self.dirty_from = Some(0);
        self.dirty_until = (self.doc.lines.len() - 1) as u32;
        self.run(self.line_budget as usize)
    }

    /// Cached spans for a line range (e.g. repaint on scroll). Lines at or
    /// past a pending frontier still return their pre-edit spans.
    pub fn spans_for_lines(&self, first: u32, count: u32) -> Vec<LineSpans> {
        let starts = self.doc.line_starts_utf16();
        let end = (first as usize).saturating_add(count as usize).min(self.cache.len());
        (first as usize..end)
            .map(|i| LineSpans {
                line: i as u32,
                line_start_utf16: starts[i],
                spans: self.cache[i].spans.clone(),
            })
            .collect()
    }

    /// The style table; `Span::style_id` indexes into it. Stable until
    /// [`set_theme`](Self::set_theme).
    pub fn style_table(&self) -> Vec<Style> {
        self.table.clone()
    }

    pub fn line_count(&self) -> u32 {
        self.doc.lines.len() as u32
    }

    /// The document as the session sees it (diagnostics/tests).
    pub fn text(&self) -> String {
        self.doc.lines.iter().map(|l| l.text.as_str()).collect()
    }

    /// How many lines the most recent pass re-highlighted. A prose keystroke
    /// on an already-highlighted document should report 1–2; larger numbers
    /// mean the edit cascaded (or convergence failed to hold).
    pub fn last_pass_processed(&self) -> u32 {
        self.last_pass_processed
    }

    fn reset_style_table(&mut self) {
        self.memo.clear();
        self.keys.clear();
        self.table = vec![Style { fg: self.default_fg, bold: false, italic: false, monospace: false }];
        self.keys.insert((pack(self.default_fg), 0, false), 0);
    }

    /// The core pass: highlight forward from the dirty frontier until
    /// convergence, EOF, or budget exhaustion.
    fn run(&mut self, budget: usize) -> Update {
        self.last_pass_processed = 0;
        let Some(start) = self.dirty_from else { return Update::empty() };
        let start = start as usize;
        if start >= self.doc.lines.len() {
            self.dirty_from = None;
            self.dirty_until = 0;
            return Update::empty();
        }

        let ss = syntax_set();
        let highlighter = Highlighter::new(&self.theme);
        let mut changed: Vec<(u32, Vec<Span>)> = Vec::new();

        debug_assert!(self.cache[start].entry_valid, "dirty frontier must have a valid entry state");
        let mut parse = self.cache[start].entry_parse.clone();
        let mut stack = self.cache[start].entry_stack.clone();

        let mut i = start;
        let mut processed = 0usize;
        loop {
            if processed >= budget {
                // Record the entry state we have already computed for line i
                // so the continuation can resume here.
                self.cache[i].entry_parse = parse;
                self.cache[i].entry_stack = stack;
                self.cache[i].entry_valid = true;
                self.dirty_from = Some(i as u32);
                break;
            }

            self.cache[i].entry_parse = parse.clone();
            self.cache[i].entry_stack = stack.clone();
            self.cache[i].entry_valid = true;

            let line = &self.doc.lines[i].text;
            let ops = parse.parse_line(line, ss).unwrap_or_default();
            let spans = highlight_line(
                line,
                &ops,
                &mut stack,
                &highlighter,
                &mut self.memo,
                &mut self.keys,
                &mut self.table,
            );
            if spans != self.cache[i].spans {
                self.cache[i].spans = spans.clone();
                changed.push((i as u32, spans));
            }
            processed += 1;

            let next = i + 1;
            if next >= self.doc.lines.len() {
                self.dirty_from = None;
                self.dirty_until = 0;
                break;
            }
            // Convergence: if the state we exit with matches what the next
            // line last started with, nothing below can change — provided we
            // are past every line the splices dirtied.
            if (i as u32) >= self.dirty_until
                && self.cache[next].entry_valid
                && self.cache[next].entry_parse == parse
                && self.cache[next].entry_stack == stack
            {
                self.dirty_from = None;
                self.dirty_until = 0;
                break;
            }
            i = next;
        }

        self.last_pass_processed = processed as u32;

        if processed > 0 {
            if let Some(hl) = self.fence_highlighter.clone() {
                let end = (start + processed - 1) as u32;
                self.apply_fence_overlay(hl.as_ref(), start as u32, end, &mut changed);
            }
        }

        let starts = self.doc.line_starts_utf16();
        Update {
            lines: changed
                .into_iter()
                .map(|(line, spans)| LineSpans {
                    line,
                    line_start_utf16: starts[line as usize],
                    spans,
                })
                .collect(),
            line_delta: 0,
            pending_from_line: self.dirty_from,
        }
    }

    /// Replace syntect's spans with the plugin's for every owned fence whose
    /// interior lies fully within `[start, end]` (this call's processed
    /// window — see `run`'s convergence loop). A fence spanning two separate
    /// budget windows is picked up in the call whose window first reaches
    /// its closing line: every earlier line was already highlighted by an
    /// earlier call (processing is strictly sequential from line 0), so the
    /// whole interior is cache-fresh by then.
    fn apply_fence_overlay(
        &mut self,
        hl: &dyn FenceHighlighter,
        start: u32,
        end: u32,
        changed: &mut Vec<(u32, Vec<Span>)>,
    ) {
        let highlighter = Highlighter::new(&self.theme);
        let fences = find_fences(&self.doc);
        let mut touched = false;
        for fence in fences {
            if fence.interior_first > fence.interior_last {
                continue;
            }
            let f_last = fence.interior_last as u32;
            if f_last < start || f_last > end || !hl.supports(&fence.lang) {
                continue;
            }

            let mut body = String::new();
            let mut line_ranges: Vec<(usize, usize)> = Vec::new();
            for idx in fence.interior_first..=fence.interior_last {
                let raw = self.doc.lines[idx].text.as_str();
                let content = raw.strip_suffix('\n').unwrap_or(raw);
                let body_start = body.len();
                body.push_str(content);
                line_ranges.push((body_start, content.len()));
                if idx != fence.interior_last {
                    body.push('\n');
                }
            }
            let Some(mut spans) = hl.highlight(&fence.lang, &body) else { continue };
            spans.sort_by_key(|s| s.start_byte);

            let base_scopes =
                vec![Scope::new("text.html.markdown").expect("static scope"), Scope::new("markup.raw.code-fence").expect("static scope")];
            let default_id = style_id_for(&base_scopes, &highlighter, &mut self.memo, &mut self.keys, &mut self.table);

            for (li, &(line_start, line_len)) in line_ranges.iter().enumerate() {
                let line_idx = fence.interior_first + li;
                let line_end = line_start + line_len;
                let mut covered: Vec<(usize, usize, u16)> = Vec::new();
                for span in &spans {
                    let s = span.start_byte.max(line_start);
                    let e = (span.start_byte + span.len_bytes).min(line_end);
                    if e <= s {
                        continue;
                    }
                    let style_id = match span.capture.scope() {
                        Some(scope) => {
                            let mut sc = base_scopes.clone();
                            sc.push(Scope::new(scope).expect("static scope"));
                            style_id_for(&sc, &highlighter, &mut self.memo, &mut self.keys, &mut self.table)
                        }
                        None => default_id,
                    };
                    covered.push((s - line_start, e - line_start, style_id));
                }
                covered.sort_by_key(|c| c.0);
                let raw = self.doc.lines[line_idx].text.as_str();
                let content = raw.strip_suffix('\n').unwrap_or(raw);
                let new_spans = overlay_line_spans(content, &covered, default_id);
                if new_spans != self.cache[line_idx].spans {
                    self.cache[line_idx].spans = new_spans.clone();
                    touched = true;
                    if let Some(entry) = changed.iter_mut().find(|(l, _)| *l as usize == line_idx) {
                        entry.1 = new_spans;
                    } else {
                        changed.push((line_idx as u32, new_spans));
                    }
                }
            }
        }
        if touched {
            changed.sort_by_key(|(l, _)| *l);
        }
    }
}

/// A fenced-code region found by [`find_fences`]. `interior_first >
/// interior_last` marks an empty fence (open line immediately followed by
/// close, or no close before EOF with nothing after the open).
struct FenceRegion {
    lang: String,
    interior_first: usize,
    interior_last: usize,
}

/// Scan the document for fenced-code blocks (` ``` ` or `~~~`, >=3 chars,
/// <4 spaces indent — matching CommonMark's fence rule closely enough for
/// this purpose). Recomputed fresh from `doc` every pass; not cached, since
/// a line scan of a document this size is microseconds (see the T0 plan).
fn find_fences(doc: &Document) -> Vec<FenceRegion> {
    let mut fences = Vec::new();
    let n = doc.lines.len();
    let mut i = 0usize;
    while i < n {
        let raw = doc.lines[i].text.as_str();
        let line = raw.strip_suffix('\n').unwrap_or(raw);
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if indent < 4 {
            if let Some((ch, count, info)) = fence_open(trimmed) {
                let lang = info.split_whitespace().next().unwrap_or("").to_lowercase();
                let interior_first = i + 1;
                let mut j = interior_first;
                while j < n {
                    let raw2 = doc.lines[j].text.as_str();
                    let l2 = raw2.strip_suffix('\n').unwrap_or(raw2);
                    let t2 = l2.trim_start();
                    let ind2 = l2.len() - t2.len();
                    if ind2 < 4 && !t2.is_empty() && t2.len() >= count && t2.chars().all(|c| c == ch) {
                        break;
                    }
                    j += 1;
                }
                fences.push(FenceRegion { lang, interior_first, interior_last: j.saturating_sub(1) });
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    fences
}

/// `trimmed` is a line with leading whitespace already stripped. Returns
/// the fence char, run length, and trimmed info string when `trimmed` opens
/// a fence.
fn fence_open(trimmed: &str) -> Option<(char, usize, &str)> {
    let ch = trimmed.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let count = trimmed.chars().take_while(|&c| c == ch).count();
    if count < 3 {
        return None;
    }
    let rest = trimmed[count..].trim();
    if ch == '`' && rest.contains('`') {
        return None; // backtick fences can't have a backtick in the info string
    }
    Some((ch, count, rest))
}

/// Build one line's overlay spans: `covered` are non-overlapping, ascending,
/// line-local byte ranges with their resolved style id; gaps take
/// `default_id`.
fn overlay_line_spans(content: &str, covered: &[(usize, usize, u16)], default_id: u16) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut byte_cursor = 0usize;
    for &(cs, ce, sid) in covered {
        push_overlay_span(&mut spans, content, byte_cursor, cs, default_id);
        push_overlay_span(&mut spans, content, cs, ce, sid);
        byte_cursor = byte_cursor.max(ce);
    }
    push_overlay_span(&mut spans, content, byte_cursor, content.len(), default_id);
    spans
}

fn push_overlay_span(spans: &mut Vec<Span>, content: &str, from_byte: usize, to_byte: usize, style_id: u16) {
    if to_byte <= from_byte {
        return;
    }
    let start_utf16 = content[..from_byte].encode_utf16().count() as u32;
    let end_utf16 = content[..to_byte].encode_utf16().count() as u32;
    let len_utf16 = end_utf16 - start_utf16;
    if len_utf16 == 0 {
        return;
    }
    if let Some(last) = spans.last_mut() {
        if last.style_id == style_id && last.start_utf16 + last.len_utf16 == start_utf16 {
            last.len_utf16 += len_utf16;
            return;
        }
    }
    spans.push(Span { start_utf16, len_utf16, style_id });
}

fn pack(fg: [u8; 4]) -> u32 {
    u32::from_be_bytes(fg)
}

fn mono_scopes() -> (&'static Scope, &'static Scope) {
    static SCOPES: OnceLock<(Scope, Scope)> = OnceLock::new();
    let (raw, source) = SCOPES.get_or_init(|| {
        (Scope::new("markup.raw").expect("static scope"), Scope::new("source").expect("static scope"))
    });
    (raw, source)
}

/// Tokenize one line's parse ops into merged, UTF-16-addressed spans,
/// advancing `stack` to the line's exit state.
fn highlight_line(
    line: &str,
    ops: &[(usize, ScopeStackOp)],
    stack: &mut ScopeStack,
    highlighter: &Highlighter,
    memo: &mut HashMap<Vec<Scope>, u16>,
    keys: &mut HashMap<StyleKey, u16>,
    table: &mut Vec<Style>,
) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut pos_byte = 0usize;
    let mut pos_utf16 = 0u32;
    let mut chars = line.char_indices().peekable();

    // Advance the char cursor to `to_byte`, returning UTF-16 units consumed.
    let mut advance_to = |to_byte: usize, pos_utf16: &mut u32| -> u32 {
        let before = *pos_utf16;
        while let Some(&(idx, ch)) = chars.peek() {
            if idx >= to_byte {
                break;
            }
            *pos_utf16 += ch.len_utf16() as u32;
            chars.next();
        }
        *pos_utf16 - before
    };

    let mut emit = |from_byte: usize,
                    to_byte: usize,
                    stack: &ScopeStack,
                    pos_utf16: &mut u32,
                    spans: &mut Vec<Span>,
                    memo: &mut HashMap<Vec<Scope>, u16>,
                    keys: &mut HashMap<StyleKey, u16>,
                    table: &mut Vec<Style>| {
        if to_byte <= from_byte {
            return;
        }
        let start_utf16 = *pos_utf16;
        let len_utf16 = advance_to(to_byte, pos_utf16);
        if len_utf16 == 0 {
            return;
        }
        let style_id = style_id_for(stack.as_slice(), highlighter, memo, keys, table);
        // Merge with the previous span when styles are identical.
        if let Some(last) = spans.last_mut() {
            if last.style_id == style_id && last.start_utf16 + last.len_utf16 == start_utf16 {
                last.len_utf16 += len_utf16;
                return;
            }
        }
        spans.push(Span { start_utf16, len_utf16, style_id });
    };

    for (off, op) in ops {
        emit(pos_byte, *off, stack, &mut pos_utf16, &mut spans, memo, keys, table);
        pos_byte = pos_byte.max(*off);
        let _ = stack.apply(op);
    }
    emit(pos_byte, line.len(), stack, &mut pos_utf16, &mut spans, memo, keys, table);
    spans
}

/// Resolves (and interns) the style id for a scope stack. Used both for the
/// syntect parse (`stack.as_slice()`, root scope at index 0) and for the
/// fence overlay's synthetic stacks (`[markdown root, markup.raw.code-fence,
/// <capture scope>?]`, same shape so the monospace/root convention holds).
fn style_id_for(
    scopes: &[Scope],
    highlighter: &Highlighter,
    memo: &mut HashMap<Vec<Scope>, u16>,
    keys: &mut HashMap<StyleKey, u16>,
    table: &mut Vec<Style>,
) -> u16 {
    if let Some(&id) = memo.get(scopes) {
        return id;
    }
    let resolved = highlighter.style_for_stack(scopes);
    let (raw, source) = mono_scopes();
    let monospace = scopes
        .iter()
        .skip(1) // index 0 is the markdown root
        .any(|s| raw.is_prefix_of(*s) || source.is_prefix_of(*s));
    let style = Style {
        fg: [resolved.foreground.r, resolved.foreground.g, resolved.foreground.b, resolved.foreground.a],
        bold: resolved.font_style.contains(FontStyle::BOLD),
        italic: resolved.font_style.contains(FontStyle::ITALIC),
        monospace,
    };
    let key: StyleKey = (
        pack(style.fg),
        (style.bold as u8) | ((style.italic as u8) << 1),
        style.monospace,
    );
    let id = *keys.entry(key).or_insert_with(|| {
        let id = table.len() as u16;
        table.push(style);
        id
    });
    memo.insert(scopes.to_vec(), id);
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interior::{Capture, InteriorSpan};

    fn test_theme() -> ThemeSpec {
        ThemeSpec {
            default_fg: [220, 220, 220, 255],
            rules: vec![
                crate::ThemeRule { scopes: "markup.heading".into(), fg: Some([100, 149, 237, 255]), bold: true, italic: false },
                crate::ThemeRule { scopes: "markup.bold".into(), fg: None, bold: true, italic: false },
                crate::ThemeRule { scopes: "markup.raw".into(), fg: Some([180, 180, 160, 255]), bold: false, italic: false },
                crate::ThemeRule { scopes: "keyword, storage".into(), fg: Some([255, 121, 198, 255]), bold: false, italic: false },
                crate::ThemeRule { scopes: "string".into(), fg: Some([80, 250, 123, 255]), bold: false, italic: false },
            ],
        }
    }

    fn drain(session: &mut Session, mut update: Update) -> Vec<LineSpans> {
        let mut all = update.lines.clone();
        while update.pending_from_line.is_some() {
            update = session.continue_highlight(DEFAULT_LINE_BUDGET);
            all.extend(update.lines.iter().cloned());
        }
        all
    }

    fn set_and_drain(session: &mut Session, text: &str) -> Vec<LineSpans> {
        let update = session.set_text(text);
        drain(session, update)
    }

    type ResolvedLine = (u32, Vec<(u32, u32, Style)>);

    /// Spans with style ids resolved to concrete styles, for comparisons
    /// across sessions (interning order is history-dependent).
    fn resolved_lines(session: &Session) -> Vec<ResolvedLine> {
        let table = session.style_table();
        session
            .spans_for_lines(0, session.line_count())
            .into_iter()
            .map(|l| {
                (
                    l.line,
                    l.spans
                        .iter()
                        .map(|s| (s.start_utf16, s.len_utf16, table[s.style_id as usize]))
                        .collect(),
                )
            })
            .collect()
    }

    fn style_of(session: &Session, spans: &[Span], utf16_col: u32) -> Style {
        let table = session.style_table();
        let span = spans
            .iter()
            .find(|s| utf16_col >= s.start_utf16 && utf16_col < s.start_utf16 + s.len_utf16)
            .unwrap_or_else(|| panic!("no span at col {utf16_col}: {spans:?}"));
        table[span.style_id as usize]
    }

    #[test]
    fn heading_is_styled_bold() {
        let mut s = Session::new(test_theme());
        set_and_drain(&mut s, "# Title\nplain\n");
        let line0 = &s.spans_for_lines(0, 1)[0];
        let st = style_of(&s, &line0.spans, 2);
        assert!(st.bold, "heading should be bold: {st:?}");
        assert_eq!(st.fg, [100, 149, 237, 255]);
    }

    #[test]
    fn swift_fence_interior_is_monospace_and_keyword_styled() {
        let mut s = Session::new(test_theme());
        set_and_drain(&mut s, "intro\n```swift\nlet x = \"hi\"\n```\nafter\n");
        let code = &s.spans_for_lines(2, 1)[0];
        let kw = style_of(&s, &code.spans, 0); // `let`
        assert!(kw.monospace, "fence interior must be monospace: {kw:?}");
        assert_eq!(kw.fg, [255, 121, 198, 255], "swift `let` should take the keyword color");
        let string_style = style_of(&s, &code.spans, 9); // inside "hi"
        assert_eq!(string_style.fg, [80, 250, 123, 255]);
    }

    #[test]
    fn unknown_fence_language_degrades_gracefully() {
        let mut s = Session::new(test_theme());
        set_and_drain(&mut s, "```zzz-not-a-language\nsome text\n```\n");
        let interior = &s.spans_for_lines(1, 1)[0];
        assert!(!interior.spans.is_empty());
        let st = style_of(&s, &interior.spans, 2);
        assert!(st.monospace, "raw fence interior should still be monospace: {st:?}");
    }

    /// mde-hl-grammar-trim-20: a fence tagged with a language whose grammar
    /// was dropped from the keep-list (Markdown.sublime-syntax still embeds
    /// it by scope, but that scope no longer resolves to a packed syntax)
    /// must degrade the same way an always-unknown tag does — raw monospace
    /// spans, not a panic and not empty spans.
    #[test]
    fn dropped_grammar_fence_language_degrades_gracefully() {
        let mut s = Session::new(test_theme());
        set_and_drain(&mut s, "```scala\nsome text\n```\n");
        let interior = &s.spans_for_lines(1, 1)[0];
        assert!(!interior.spans.is_empty());
        let st = style_of(&s, &interior.spans, 2);
        assert!(st.monospace, "raw fence interior should still be monospace: {st:?}");
    }

    #[test]
    #[allow(clippy::format_collect)]
    fn typing_in_prose_touches_one_line() {
        let mut s = Session::new(test_theme());
        let text = (0..200).map(|i| format!("line {i} of prose\n")).collect::<String>();
        set_and_drain(&mut s, &text);
        let update = s.apply_edit(Edit { start_utf16: 17 * 3 + 2, len_utf16: 0, replacement: "x".into() });
        assert_eq!(update.pending_from_line, None);
        assert!(update.lines.len() <= 2, "prose keystroke should not cascade: {} lines", update.lines.len());
        assert_eq!(update.line_delta, 0);
    }

    #[test]
    fn prose_keystroke_is_local_after_full_highlight() {
        let mut s = Session::new(test_theme());
        let mut text = String::new();
        for section in 0..100 {
            text.push_str(&format!("## Section {section}\n\nprose **body** text\n"));
            text.push_str("```swift\nlet x = 1\n```\n");
        }
        set_and_drain(&mut s, &text);

        // First keystroke after the initial pass: convergence must hold
        // across the set_text pass → edit pass boundary. Target a prose line
        // (line 2 of section 50; 6 lines per section) so no cascade is due.
        let mid: u64 = text
            .split_inclusive('\n')
            .take(50 * 6 + 2)
            .map(|l| l.encode_utf16().count() as u64)
            .sum::<u64>()
            + 3;
        let u = s.apply_edit(Edit { start_utf16: mid, len_utf16: 0, replacement: "x".into() });
        assert!(u.pending_from_line.is_none());
        assert!(
            s.last_pass_processed() <= 3,
            "first post-highlight keystroke re-processed {} lines — convergence is not holding \
             across pass lineages",
            s.last_pass_processed()
        );

        // And again on the immediately following keystroke.
        let u = s.apply_edit(Edit { start_utf16: mid + 1, len_utf16: 0, replacement: "y".into() });
        assert!(u.pending_from_line.is_none());
        assert!(s.last_pass_processed() <= 3, "second keystroke re-processed {} lines", s.last_pass_processed());
    }

    #[test]
    #[allow(clippy::format_collect)]
    fn opening_a_fence_cascades_and_continuation_converges() {
        let mut s = Session::new(test_theme());
        let text = (0..400).map(|i| format!("prose line {i}\n")).collect::<String>();
        set_and_drain(&mut s, &text);
        // Type ```swift at the start of line 10.
        let starts: u64 = (0..10).map(|i| format!("prose line {i}\n").encode_utf16().count() as u64).sum();
        let update = s.apply_edit(Edit { start_utf16: starts, len_utf16: 0, replacement: "```swift\n".into() });
        assert_eq!(update.line_delta, 1);
        assert!(update.pending_from_line.is_some(), "fence open should exceed the budget");
        let all = drain(&mut s, update);
        assert!(all.len() > 300, "fence open should restyle the rest of the doc, got {}", all.len());
        // Everything below the fence is now monospace raw.
        let below = &s.spans_for_lines(50, 1)[0];
        assert!(style_of(&s, &below.spans, 3).monospace);
    }

    #[test]
    fn incremental_matches_fresh_after_scripted_edits() {
        let script: Vec<(u64, u64, &str)> = vec![
            (0, 0, "# Head\n\ntext **bold** here\n"),
            (8, 0, "```swift\nlet a = 1\n```\n"),
            (9, 0, "// c\n"),           // inside the fence
            (8, 14, ""),                 // delete "\nlet a = 1\n```" partially
            (0, 2, "## "),               // change heading level
            (5, 0, "🦀漢 mixed 🚀\n"),  // multibyte content
            (3, 4, "X"),
        ];
        let mut incremental = Session::new(test_theme());
        set_and_drain(&mut incremental, "");
        for (start, len, repl) in &script {
            let u = incremental.apply_edit(Edit {
                start_utf16: *start,
                len_utf16: *len,
                replacement: (*repl).to_string(),
            });
            drain(&mut incremental, u);
        }
        let mut fresh = Session::new(test_theme());
        let final_text = incremental.text();
        set_and_drain(&mut fresh, &final_text);
        assert_eq!(incremental.line_count(), fresh.line_count());
        // Style ids are interned in order of first appearance, so the two
        // sessions number them differently — compare resolved styles.
        assert_eq!(
            resolved_lines(&incremental),
            resolved_lines(&fresh),
            "incremental state must equal fresh highlight of the same text"
        );
    }

    #[test]
    fn theme_change_reissues_all_lines_with_new_table() {
        let mut s = Session::new(test_theme());
        set_and_drain(&mut s, "# T\ntext\n");
        let mut other = test_theme();
        other.rules[0].fg = Some([1, 2, 3, 255]);
        let update = s.set_theme(other);
        let all = drain(&mut s, update);
        assert!(all.iter().any(|l| l.line == 0));
        let line0 = &s.spans_for_lines(0, 1)[0];
        assert_eq!(style_of(&s, &line0.spans, 1).fg, [1, 2, 3, 255]);
    }

    #[test]
    fn spans_cover_lines_completely() {
        let mut s = Session::new(test_theme());
        set_and_drain(&mut s, "# Title with **bold** and `code`\n");
        let line = &s.spans_for_lines(0, 1)[0];
        let mut pos = 0u32;
        for sp in &line.spans {
            assert_eq!(sp.start_utf16, pos, "spans must be contiguous: {:?}", line.spans);
            pos += sp.len_utf16;
        }
        assert_eq!(pos as usize, "# Title with **bold** and `code`\n".encode_utf16().count());
    }

    // --- Fence-interior engine seam (mde-hl-ts-engine-seam) ---

    /// Owns lang `"fake"`; marks each interior line's first whitespace-
    /// delimited word `Capture::Keyword`, leaving the rest unstyled.
    struct FakeFenceHighlighter;

    impl FenceHighlighter for FakeFenceHighlighter {
        fn supports(&self, lang: &str) -> bool {
            lang == "fake"
        }

        fn highlight(&self, _lang: &str, body: &str) -> Option<Vec<InteriorSpan>> {
            let mut spans = Vec::new();
            let mut offset = 0usize;
            for line in body.split('\n') {
                if let Some(word) = line.split_whitespace().next() {
                    if !word.is_empty() {
                        spans.push(InteriorSpan { start_byte: offset, len_bytes: word.len(), capture: Capture::Keyword });
                    }
                }
                offset += line.len() + 1;
            }
            Some(spans)
        }
    }

    #[test]
    fn fence_overlay_styles_interior_leaves_delimiters_and_prose_untouched() {
        let mut s = Session::new(test_theme());
        s.set_fence_highlighter(Some(Arc::new(FakeFenceHighlighter)));
        set_and_drain(&mut s, "prose\n```fake\nalpha rest\nbeta more\n```\nafter\n");

        // Interior lines: first word takes the `keyword` color and is
        // monospace; the rest of the line is monospace but not keyword-colored.
        let interior0 = &s.spans_for_lines(2, 1)[0];
        let kw = style_of(&s, &interior0.spans, 0); // "alpha"
        assert_eq!(kw.fg, [255, 121, 198, 255], "first word should take the keyword color");
        assert!(kw.monospace);
        let rest = style_of(&s, &interior0.spans, 6); // "rest"
        assert_ne!(rest.fg, [255, 121, 198, 255], "only the first word should be keyword-colored");
        assert!(rest.monospace);

        let interior1 = &s.spans_for_lines(3, 1)[0];
        let kw1 = style_of(&s, &interior1.spans, 0); // "beta"
        assert_eq!(kw1.fg, [255, 121, 198, 255]);

        // Delimiter lines are untouched by the overlay: no keyword color.
        for delim_line in [1u32, 4] {
            let delim = &s.spans_for_lines(delim_line, 1)[0];
            assert!(
                !delim.spans.iter().any(|sp| style_of(&s, &delim.spans, sp.start_utf16).fg == [255, 121, 198, 255]),
                "fence delimiter line {delim_line} must not be overlaid"
            );
        }

        // Prose lines are untouched.
        let prose = &s.spans_for_lines(0, 1)[0];
        assert!(!prose.spans.iter().any(|sp| style_of(&s, &prose.spans, sp.start_utf16).fg == [255, 121, 198, 255]));
    }

    #[test]
    fn edit_inside_owned_fence_reoverlays_prose_edit_does_not_touch_it() {
        let mut s = Session::new(test_theme());
        s.set_fence_highlighter(Some(Arc::new(FakeFenceHighlighter)));
        set_and_drain(&mut s, "prose\n```fake\nalpha one\n```\nafter\n");

        // Edit inside the fence interior, right after "alpha".
        let fence_line_start: u64 = "prose\n```fake\n".encode_utf16().count() as u64;
        let update = s.apply_edit(Edit { start_utf16: fence_line_start + 5, len_utf16: 0, replacement: "x".into() });
        let lines = drain(&mut s, update);
        assert!(lines.iter().any(|l| l.line == 2), "edited fence-interior line should be reported");
        let interior = &s.spans_for_lines(2, 1)[0];
        let kw = style_of(&s, &interior.spans, 0);
        assert_eq!(kw.fg, [255, 121, 198, 255], "overlay must re-apply after an edit inside an owned fence");

        // Edit in prose, well away from the fence: must not re-churn it.
        let update2 = s.apply_edit(Edit { start_utf16: 0, len_utf16: 0, replacement: "X".into() });
        let lines2 = drain(&mut s, update2);
        assert!(!lines2.iter().any(|l| l.line == 2), "prose edit must not spuriously re-touch fence lines");
    }

    #[test]
    fn incremental_matches_fresh_with_fence_overlay_installed() {
        let script: Vec<(u64, u64, &str)> = vec![
            (0, 0, "# Head\n\ntext **bold** here\n"),
            (8, 0, "```fake\none two\n```\n"),
            (9, 0, "three four\n"), // inside the fence
            (8, 10, ""),
            (0, 2, "## "),
            (5, 0, "🦀漢 mixed 🚀\n"),
            (3, 4, "X"),
        ];
        let mut incremental = Session::new(test_theme());
        incremental.set_fence_highlighter(Some(Arc::new(FakeFenceHighlighter)));
        set_and_drain(&mut incremental, "");
        for (start, len, repl) in &script {
            let u = incremental.apply_edit(Edit {
                start_utf16: *start,
                len_utf16: *len,
                replacement: (*repl).to_string(),
            });
            drain(&mut incremental, u);
        }
        let mut fresh = Session::new(test_theme());
        fresh.set_fence_highlighter(Some(Arc::new(FakeFenceHighlighter)));
        let final_text = incremental.text();
        set_and_drain(&mut fresh, &final_text);
        assert_eq!(incremental.line_count(), fresh.line_count());
        assert_eq!(
            resolved_lines(&incremental),
            resolved_lines(&fresh),
            "incremental state with overlay installed must equal fresh highlight of the same text"
        );
    }
}
