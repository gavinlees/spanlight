//! Golden span test: highlights the kitchen-sink fixture and compares
//! resolved styles (not ids) against a checked-in JSON snapshot.
//!
//! Regenerate after intentional grammar/engine changes:
//!   UPDATE_GOLDEN=1 cargo test --test golden
//!
//! This doubles as the regex-backend tripwire: if a curated grammar
//! misbehaves under fancy-regex, the diff shows up here (see Cargo.toml
//! for the documented regex-onig fallback).

use serde::{Deserialize, Serialize};
use spanlight::{Session, ThemeRule, ThemeSpec, DEFAULT_LINE_BUDGET};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct GoldenSpan {
    s: u32,   // start_utf16
    l: u32,   // len_utf16
    fg: String,
    b: bool,  // bold
    i: bool,  // italic
    m: bool,  // monospace
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct GoldenLine {
    line: u32,
    text: String,
    spans: Vec<GoldenSpan>,
}

fn theme() -> ThemeSpec {
    // Fixed palette (dracula-ish) so goldens are theme-stable.
    ThemeSpec {
        default_fg: [248, 248, 242, 255],
        rules: vec![
            ThemeRule { scopes: "markup.heading, entity.name.section".into(), fg: Some([189, 147, 249, 255]), bold: true, italic: false },
            ThemeRule { scopes: "punctuation.definition.heading, punctuation.definition.raw, meta.separator".into(), fg: Some([98, 114, 164, 255]), bold: false, italic: false },
            ThemeRule { scopes: "markup.bold".into(), fg: None, bold: true, italic: false },
            ThemeRule { scopes: "markup.italic".into(), fg: None, bold: false, italic: true },
            ThemeRule { scopes: "markup.strikethrough".into(), fg: Some([98, 114, 164, 255]), bold: false, italic: false },
            ThemeRule { scopes: "markup.underline.link".into(), fg: Some([139, 233, 253, 255]), bold: false, italic: false },
            ThemeRule { scopes: "string.other.link, constant.other.reference.link".into(), fg: Some([80, 250, 123, 255]), bold: false, italic: false },
            ThemeRule { scopes: "markup.raw".into(), fg: Some([241, 250, 140, 255]), bold: false, italic: false },
            ThemeRule { scopes: "markup.quote".into(), fg: Some([98, 114, 164, 255]), bold: false, italic: true },
            ThemeRule { scopes: "punctuation.definition.list_item".into(), fg: Some([255, 121, 198, 255]), bold: false, italic: false },
            ThemeRule { scopes: "comment".into(), fg: Some([98, 114, 164, 255]), bold: false, italic: true },
            ThemeRule { scopes: "string".into(), fg: Some([80, 250, 123, 255]), bold: false, italic: false },
            ThemeRule { scopes: "constant.numeric, constant.language, constant.character".into(), fg: Some([255, 184, 108, 255]), bold: false, italic: false },
            ThemeRule { scopes: "keyword, storage".into(), fg: Some([255, 121, 198, 255]), bold: false, italic: false },
            ThemeRule { scopes: "entity.name.function, support.function".into(), fg: Some([139, 233, 253, 255]), bold: false, italic: false },
            ThemeRule { scopes: "entity.name.type, support.type, support.class, entity.name.tag".into(), fg: Some([139, 233, 253, 255]), bold: false, italic: true },
            ThemeRule { scopes: "variable.parameter, entity.other.attribute-name".into(), fg: Some([255, 184, 108, 255]), bold: false, italic: true },
            ThemeRule { scopes: "keyword.operator, punctuation".into(), fg: Some([248, 248, 242, 255]), bold: false, italic: false },
            ThemeRule { scopes: "invalid".into(), fg: Some([255, 85, 85, 255]), bold: false, italic: false },
        ],
    }
}

fn hex(fg: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", fg[0], fg[1], fg[2], fg[3])
}

fn snapshot() -> Vec<GoldenLine> {
    let text = include_str!("fixtures/kitchen_sink.md");
    let mut s = Session::new(theme());
    let mut pending = s.set_text(text).pending_from_line;
    while pending.is_some() {
        pending = s.continue_highlight(DEFAULT_LINE_BUDGET).pending_from_line;
    }
    let table = s.style_table();
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    s.spans_for_lines(0, s.line_count())
        .into_iter()
        .map(|l| GoldenLine {
            line: l.line,
            text: lines.get(l.line as usize).unwrap_or(&"").to_string(),
            spans: l
                .spans
                .iter()
                .map(|sp| {
                    let st = table[sp.style_id as usize];
                    GoldenSpan {
                        s: sp.start_utf16,
                        l: sp.len_utf16,
                        fg: hex(st.fg),
                        b: st.bold,
                        i: st.italic,
                        m: st.monospace,
                    }
                })
                .collect(),
        })
        .collect()
}

#[test]
fn kitchen_sink_matches_golden() {
    let golden_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/kitchen_sink.golden.json");
    let actual = snapshot();

    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&golden_path, serde_json::to_string_pretty(&actual).unwrap()).unwrap();
        eprintln!("golden updated: {}", golden_path.display());
        return;
    }

    let raw = std::fs::read_to_string(&golden_path).unwrap_or_else(|_| {
        panic!(
            "missing golden file {} — generate it with UPDATE_GOLDEN=1 cargo test --test golden",
            golden_path.display()
        )
    });
    let expected: Vec<GoldenLine> = serde_json::from_str(&raw).unwrap();
    assert_eq!(actual.len(), expected.len(), "line count changed");
    for (a, e) in actual.iter().zip(expected.iter()) {
        assert_eq!(a, e, "line {} ({:?}) diverged from golden", e.line, e.text);
    }
}

/// Sanity independent of the golden file: key languages must produce
/// differentiated styling inside their fences.
#[test]
fn fences_produce_language_styling() {
    let all = snapshot();
    let find_line = |needle: &str| {
        all.iter()
            .find(|l| l.text.contains(needle))
            .unwrap_or_else(|| panic!("fixture line containing {needle:?} not found"))
    };
    for (needle, what) in [
        ("let greeting", "swift keyword"),
        ("fn main", "rust keyword"),
        ("def greet", "python keyword"),
        ("SELECT id", "sql keyword"),
        ("const x", "js keyword"),
        ("FROM alpine", "dockerfile instruction"),
        ("+++ b/foo.txt", "diff header"),
    ] {
        let line = find_line(needle);
        assert!(line.spans.iter().all(|s| s.m), "{what}: fence interior must be monospace");
        // More than one distinct color proves real per-token tokenization
        // happened, not just the flat markup.raw fallback tint (which is
        // also non-default and would otherwise pass a weaker check).
        let distinct_colors: std::collections::HashSet<&str> = line.spans.iter().map(|s| s.fg.as_str()).collect();
        assert!(
            distinct_colors.len() > 1,
            "{what}: expected multiple distinct colors (real tokenization) on {:?}, got {:?}",
            line.text,
            line.spans
        );
    }
    // Unknown language degrades to monospace raw, uncolored.
    let raw_line = find_line("plain raw fallback");
    assert!(raw_line.spans.iter().all(|s| s.m));

    // mde-hl-grammar-trim-20: languages dropped from the keep-list degrade
    // the same way — monospace raw, a single flat color, not a crash or
    // empty spans. Zig is included here (not in the color-differentiated
    // list above) precisely because it's in the drop list, not the keep list.
    for (needle, what) in [
        ("my $greeting", "perl (dropped)"),
        ("final int count", "dart (dropped)"),
        ("Get-Greeting", "powershell (dropped)"),
        ("pub fn main", "zig (dropped)"),
        ("query GetUser", "graphql (dropped)"),
        ("listen 80", "nginx (dropped)"),
    ] {
        let line = find_line(needle);
        assert!(!line.spans.is_empty(), "{what}: fence interior must not be empty");
        assert!(line.spans.iter().all(|s| s.m), "{what}: fence interior must be monospace");
        assert!(
            line.spans.iter().all(|s| s.fg == hex([241, 250, 140, 255])),
            "{what}: expected the flat markup.raw color on {:?}, got {:?}",
            line.text,
            line.spans
        );
    }
}
