//! Property test: any sequence of edits, applied incrementally (under any
//! budget, including budget=1 continuation), must leave the session
//! span-identical to a fresh highlight of the final text.

use spanlight::{Edit, Session, ThemeRule, ThemeSpec, DEFAULT_LINE_BUDGET};

fn theme() -> ThemeSpec {
    ThemeSpec {
        default_fg: [200, 200, 200, 255],
        rules: vec![
            ThemeRule { scopes: "markup.heading".into(), fg: Some([50, 100, 250, 255]), bold: true, italic: false },
            ThemeRule { scopes: "markup.bold".into(), fg: None, bold: true, italic: false },
            ThemeRule { scopes: "markup.italic".into(), fg: None, bold: false, italic: true },
            ThemeRule { scopes: "markup.raw".into(), fg: Some([170, 170, 150, 255]), bold: false, italic: false },
            ThemeRule { scopes: "keyword, storage".into(), fg: Some([250, 100, 200, 255]), bold: false, italic: false },
            ThemeRule { scopes: "string".into(), fg: Some([100, 250, 120, 255]), bold: false, italic: false },
            ThemeRule { scopes: "comment".into(), fg: Some([120, 120, 120, 255]), bold: false, italic: true },
        ],
    }
}

fn drain(session: &mut Session, mut pending: Option<u32>, budget: u32) {
    while pending.is_some() {
        pending = session.continue_highlight(budget).pending_from_line;
    }
}

/// Spans with style ids resolved to concrete styles: interning order is
/// history-dependent, so raw ids are not comparable across sessions.
fn resolved_lines(s: &Session) -> Vec<Vec<(u32, u32, spanlight::Style)>> {
    let table = s.style_table();
    s.spans_for_lines(0, s.line_count())
        .into_iter()
        .map(|l| {
            l.spans
                .iter()
                .map(|sp| (sp.start_utf16, sp.len_utf16, table[sp.style_id as usize]))
                .collect()
        })
        .collect()
}

fn assert_matches_fresh(incremental: &Session, context: &str) {
    let mut fresh = Session::new(theme());
    let text = incremental.text();
    let p = fresh.set_text(&text).pending_from_line;
    drain(&mut fresh, p, DEFAULT_LINE_BUDGET);
    assert_eq!(incremental.line_count(), fresh.line_count(), "line counts diverged {context}");
    let a = resolved_lines(incremental);
    let b = resolved_lines(&fresh);
    for (i, (la, lb)) in a.iter().zip(b.iter()).enumerate() {
        assert_eq!(la, lb, "line {i} diverged {context}");
    }
}

/// Tiny deterministic xorshift so the test needs no rand dependency.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }
}

fn total_utf16(s: &Session) -> u64 {
    s.text().encode_utf16().count() as u64
}

#[test]
#[allow(clippy::format_collect)]
fn fence_toggle_with_budget_one_continuation() {
    let mut s = Session::new(theme());
    let text = (0..60).map(|i| format!("para {i} **bold** text\n")).collect::<String>();
    let p = s.set_text(&text).pending_from_line;
    drain(&mut s, p, 1); // stress the continuation path line by line

    // Open a fence at line 5, drain at budget 1, then close it again.
    let off: u64 = text.lines().take(5).map(|l| l.encode_utf16().count() as u64 + 1).sum();
    let u = s.apply_edit(Edit { start_utf16: off, len_utf16: 0, replacement: "```swift\n".into() });
    drain(&mut s, u.pending_from_line, 1);
    assert_matches_fresh(&s, "after fence open");

    let u = s.apply_edit(Edit { start_utf16: off, len_utf16: 9, replacement: "".into() });
    drain(&mut s, u.pending_from_line, 1);
    assert_matches_fresh(&s, "after fence close");
}

#[test]
#[allow(clippy::format_collect)]
fn edit_while_continuation_pending_is_not_lost() {
    let mut s = Session::new(theme());
    let text = (0..300).map(|i| format!("line {i}\n")).collect::<String>();
    let p = s.set_text(&text).pending_from_line;
    drain(&mut s, p, DEFAULT_LINE_BUDGET);

    // Open a fence near the top (cascades, leaving a pending frontier), then
    // immediately edit far below the frontier before draining.
    let u1 = s.apply_edit(Edit { start_utf16: 0, len_utf16: 0, replacement: "```rust\n".into() });
    assert!(u1.pending_from_line.is_some());
    let far: u64 = s.text().lines().take(250).map(|l| l.encode_utf16().count() as u64 + 1).sum();
    let u2 = s.apply_edit(Edit { start_utf16: far, len_utf16: 4, replacement: "fn main() {}".into() });
    drain(&mut s, u2.pending_from_line, DEFAULT_LINE_BUDGET);
    assert_matches_fresh(&s, "after edit-below-pending-frontier");
}

#[test]
fn seeded_random_edit_storm_converges() {
    let mut rng = Rng(0x5eed_5eed_2026_0707);
    let fragments = [
        "text ", "**bold** ", "`code` ", "# h\n", "\n", "```swift\n", "```\n",
        "let x = \"s\"\n", "🦀", "漢字 ", "- item\n", "> quote\n", "[l](u) ",
    ];
    for round in 0..8 {
        let mut s = Session::new(theme());
        let p = s.set_text("# doc\n\nstarting text\n").pending_from_line;
        let budget = [1u32, 3, DEFAULT_LINE_BUDGET][round % 3];
        drain(&mut s, p, budget);
        for step in 0..120 {
            let total = total_utf16(&s);
            let start = rng.below(total + 1);
            let max_del = (total - start).min(20);
            let (len, replacement) = if rng.below(3) == 0 && max_del > 0 {
                (rng.below(max_del + 1), String::new())
            } else {
                (rng.below(max_del.min(3) + 1), fragments[rng.below(fragments.len() as u64) as usize].to_string())
            };
            let u = s.apply_edit(Edit { start_utf16: start, len_utf16: len, replacement });
            drain(&mut s, u.pending_from_line, budget);
            if step % 30 == 29 {
                assert_matches_fresh(&s, &format!("round {round} step {step}"));
            }
        }
        assert_matches_fresh(&s, &format!("round {round} end"));
    }
}
