//! Line-oriented document store with UTF-16 offset mapping.
//!
//! Invariants: there is always at least one line; every line except the last
//! ends with `\n`; the last line never contains `\n`. UTF-16 lengths count
//! the trailing `\n` as one unit, matching `NSString` semantics.

use crate::Edit;

#[derive(Debug, Clone)]
pub(crate) struct LineRecord {
    pub text: String,
    pub utf16_len: u32,
}

impl LineRecord {
    fn new(text: String) -> Self {
        let utf16_len = text.chars().map(char::len_utf16).sum::<usize>() as u32;
        LineRecord { text, utf16_len }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Document {
    pub lines: Vec<LineRecord>,
}

pub(crate) struct SpliceOutcome {
    /// First line touched by the edit (entry state of this line is unaffected).
    pub first_line: usize,
    /// Number of lines the spliced-in region now occupies.
    pub new_line_count: usize,
    pub line_delta: i32,
}

impl Document {
    pub fn new(text: &str) -> Self {
        Document { lines: split_lines(text) }
    }

    pub fn total_utf16(&self) -> u64 {
        self.lines.iter().map(|l| l.utf16_len as u64).sum()
    }

    /// Absolute UTF-16 start offsets per line (prefix sums).
    pub fn line_starts_utf16(&self) -> Vec<u64> {
        let mut starts = Vec::with_capacity(self.lines.len());
        let mut acc = 0u64;
        for l in &self.lines {
            starts.push(acc);
            acc += l.utf16_len as u64;
        }
        starts
    }

    /// Map a doc-global UTF-16 offset to (line index, byte offset in line).
    /// Offsets are clamped to the document; an offset landing inside a
    /// surrogate pair is floored to the char boundary.
    fn locate(&self, utf16_off: u64) -> (usize, usize) {
        let mut remaining = utf16_off;
        for (i, l) in self.lines.iter().enumerate() {
            let len = l.utf16_len as u64;
            // The offset belongs to this line when it falls before the line's
            // end; the exact end lands at the start of the next line except
            // on the final line.
            if remaining < len || (i == self.lines.len() - 1) {
                return (i, utf16_col_to_byte(&l.text, remaining.min(len)));
            }
            remaining -= len;
        }
        (0, 0) // unreachable: lines is never empty
    }

    /// Replace the UTF-16 range described by `edit` with its replacement,
    /// keeping the line invariants. Returns which lines were re-spliced.
    pub fn splice(&mut self, edit: &Edit) -> SpliceOutcome {
        let total = self.total_utf16();
        let start = edit.start_utf16.min(total);
        let end = edit.start_utf16.saturating_add(edit.len_utf16).min(total);
        let (l0, b0) = self.locate(start);
        let (l1, b1) = self.locate(end);

        let mut combined =
            String::with_capacity(b0 + edit.replacement.len() + (self.lines[l1].text.len() - b1));
        combined.push_str(&self.lines[l0].text[..b0]);
        combined.push_str(&edit.replacement);
        combined.push_str(&self.lines[l1].text[b1..]);

        let mut new_lines = split_lines(&combined);
        // A spliced region that ends with `\n` only needs its trailing empty
        // line when it is the tail of the document; mid-document, the next
        // line already exists.
        if l1 < self.lines.len() - 1 && new_lines.last().is_some_and(|l| l.text.is_empty()) {
            new_lines.pop();
            // combined == "" mid-document means the edit deleted the lines
            // entirely; the region contributes no lines.
        }

        let removed = l1 - l0 + 1;
        let new_line_count = new_lines.len();
        self.lines.splice(l0..=l1, new_lines);
        SpliceOutcome {
            first_line: l0,
            new_line_count,
            line_delta: new_line_count as i32 - removed as i32,
        }
    }
}

/// Split into line records, keeping `\n` terminators, upholding the
/// document invariants (≥1 line; trailing `\n` implies a final empty line).
fn split_lines(text: &str) -> Vec<LineRecord> {
    let mut out: Vec<LineRecord> =
        text.split_inclusive('\n').map(|s| LineRecord::new(s.to_string())).collect();
    if out.is_empty() || out.last().is_some_and(|l| l.text.ends_with('\n')) {
        out.push(LineRecord::new(String::new()));
    }
    out
}

/// Byte offset of the given UTF-16 column in `line`, floored to a char
/// boundary if the column splits a surrogate pair.
fn utf16_col_to_byte(line: &str, col_utf16: u64) -> usize {
    let mut units = 0u64;
    for (byte_idx, ch) in line.char_indices() {
        // The column lands at this char's start (units == col) or inside it
        // (units < col < units + width): both map to the char's start byte.
        if units + ch.len_utf16() as u64 > col_utf16 {
            return byte_idx;
        }
        units += ch.len_utf16() as u64;
    }
    line.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_text(d: &Document) -> String {
        d.lines.iter().map(|l| l.text.as_str()).collect()
    }

    fn splice(d: &mut Document, start: u64, len: u64, replacement: &str) -> SpliceOutcome {
        d.splice(&Edit { start_utf16: start, len_utf16: len, replacement: replacement.into() })
    }

    #[test]
    fn empty_doc_has_one_empty_line() {
        let d = Document::new("");
        assert_eq!(d.lines.len(), 1);
        assert_eq!(d.lines[0].text, "");
    }

    #[test]
    fn trailing_newline_yields_final_empty_line() {
        let d = Document::new("a\nb\n");
        assert_eq!(d.lines.len(), 3);
        assert_eq!(d.lines[2].text, "");
    }

    #[test]
    fn insert_within_line() {
        let mut d = Document::new("hello\nworld");
        let out = splice(&mut d, 7, 0, "XY");
        assert_eq!(doc_text(&d), "hello\nwXYorld");
        assert_eq!(out.first_line, 1);
        assert_eq!(out.line_delta, 0);
        assert_eq!(out.new_line_count, 1);
    }

    #[test]
    fn insert_newline_splits_line() {
        let mut d = Document::new("hello");
        let out = splice(&mut d, 2, 0, "\n");
        assert_eq!(doc_text(&d), "he\nllo");
        assert_eq!(d.lines.len(), 2);
        assert_eq!(out.line_delta, 1);
    }

    #[test]
    fn delete_newline_joins_lines() {
        let mut d = Document::new("ab\ncd");
        let out = splice(&mut d, 2, 1, "");
        assert_eq!(doc_text(&d), "abcd");
        assert_eq!(d.lines.len(), 1);
        assert_eq!(out.line_delta, -1);
    }

    #[test]
    fn multiline_replacement_spanning_lines() {
        let mut d = Document::new("one\ntwo\nthree");
        // Replace "e\ntwo\nth" (offsets 2..10) with "X\nY".
        let out = splice(&mut d, 2, 8, "X\nY");
        assert_eq!(doc_text(&d), "onX\nYree");
        assert_eq!(d.lines.len(), 2);
        assert_eq!(out.first_line, 0);
        assert_eq!(out.line_delta, -1);
    }

    #[test]
    fn append_at_end_and_clamping() {
        let mut d = Document::new("ab");
        splice(&mut d, 99, 5, "!");
        assert_eq!(doc_text(&d), "ab!");
    }

    #[test]
    fn insert_trailing_newline_at_eof_creates_empty_line() {
        let mut d = Document::new("ab");
        let out = splice(&mut d, 2, 0, "\n");
        assert_eq!(d.lines.len(), 2);
        assert_eq!(d.lines[1].text, "");
        assert_eq!(out.line_delta, 1);
    }

    #[test]
    fn delete_entire_middle_line() {
        let mut d = Document::new("a\nbb\nc");
        // "bb\n" is offsets 2..5.
        let out = splice(&mut d, 2, 3, "");
        assert_eq!(doc_text(&d), "a\nc");
        assert_eq!(d.lines.len(), 2);
        assert_eq!(out.line_delta, -1);
    }

    #[test]
    fn utf16_offsets_with_emoji_and_cjk() {
        // "🦀" = 2 UTF-16 units, 4 bytes; "漢" = 1 unit, 3 bytes.
        let mut d = Document::new("🦀漢x\nrest");
        assert_eq!(d.lines[0].utf16_len, 5); // 2 + 1 + 1 + newline
        splice(&mut d, 3, 1, "Y"); // replaces "x"
        assert_eq!(doc_text(&d), "🦀漢Y\nrest");
        // Offset inside the surrogate pair floors to the char start.
        let (line, byte) = d.locate(1);
        assert_eq!((line, byte), (0, 0));
    }

    #[test]
    fn line_starts_are_prefix_sums() {
        let d = Document::new("ab\n🦀\nc");
        assert_eq!(d.line_starts_utf16(), vec![0, 3, 6]);
    }
}
