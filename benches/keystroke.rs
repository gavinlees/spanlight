//! Per-keystroke latency on a 5k-line markdown document (~30% fenced code).
//!
//!   cargo bench
//!
//! Prints one `spanlight/<profile>` summary line per profile with p50/p95.
//! The desktop gate for the plan is p95 < 4 ms per edit (headroom for the
//! 8 ms on-device budget owned by the iOS editor issue).

use criterion::{criterion_group, criterion_main, Criterion};
use spanlight::{Edit, Session, ThemeRule, ThemeSpec, DEFAULT_LINE_BUDGET};
use std::time::{Duration, Instant};

fn theme() -> ThemeSpec {
    ThemeSpec {
        default_fg: [220, 220, 220, 255],
        rules: vec![
            ThemeRule { scopes: "markup.heading".into(), fg: Some([100, 149, 237, 255]), bold: true, italic: false },
            ThemeRule { scopes: "markup.bold".into(), fg: None, bold: true, italic: false },
            ThemeRule { scopes: "markup.raw".into(), fg: Some([241, 250, 140, 255]), bold: false, italic: false },
            ThemeRule { scopes: "keyword, storage".into(), fg: Some([255, 121, 198, 255]), bold: false, italic: false },
            ThemeRule { scopes: "string".into(), fg: Some([80, 250, 123, 255]), bold: false, italic: false },
            ThemeRule { scopes: "comment".into(), fg: Some([98, 114, 164, 255]), bold: false, italic: true },
        ],
    }
}

fn five_k_doc() -> String {
    let mut out = String::new();
    for section in 0..250 {
        out.push_str(&format!("## Section {section}\n\n"));
        for p in 0..10 {
            out.push_str(&format!(
                "Paragraph {p} with **bold**, *italic*, `code`, and a [link](https://example.com/{section}).\n"
            ));
        }
        out.push_str("```swift\n");
        out.push_str("import Foundation\n");
        out.push_str(&format!("let value{section}: Int = {section} // comment\n"));
        out.push_str("func compute(_ x: Int) -> Int { return x * 2 }\n");
        out.push_str("```\n\n");
    }
    out // 250 sections × 18 lines = 4500 lines
}

fn ready_session(text: &str) -> Session {
    let mut s = Session::new(theme());
    let mut pending = s.set_text(text).pending_from_line;
    while pending.is_some() {
        pending = s.continue_highlight(u32::MAX / 2).pending_from_line;
    }
    s
}

fn line_start_utf16(text: &str, line: usize) -> u64 {
    text.split_inclusive('\n').take(line).map(|l| l.encode_utf16().count() as u64).sum()
}

struct Stats {
    label: &'static str,
    samples: Vec<Duration>,
}

impl Stats {
    fn new(label: &'static str) -> Self {
        Stats { label, samples: Vec::new() }
    }
}

impl Drop for Stats {
    fn drop(&mut self) {
        if self.samples.is_empty() {
            return;
        }
        self.samples.sort();
        let p = |q: f64| self.samples[((self.samples.len() - 1) as f64 * q) as usize];
        println!(
            "\nspanlight/{}: p50={:?} p95={:?} max={:?} (n={})",
            self.label,
            p(0.50),
            p(0.95),
            self.samples[self.samples.len() - 1],
            self.samples.len()
        );
    }
}

fn bench_keystrokes(c: &mut Criterion) {
    let text = five_k_doc();
    let mut group = c.benchmark_group("keystroke");
    group.sample_size(20).warm_up_time(Duration::from_millis(500)).measurement_time(Duration::from_secs(3));

    // Profile 1: typing prose mid-document. Timed: the insert keystroke.
    // Untimed: a compensating delete, so the document stays in steady state
    // (otherwise the edited line grows by one char per iteration and the
    // bench measures ever-longer-line re-highlights instead of keystrokes).
    // Sections are 18 lines; global line 2489 is a paragraph of section 138.
    {
        let mut s = ready_session(&text);
        let base = line_start_utf16(&text, 2489) + 3;
        let mut stats = Stats::new("prose");
        let mut diagnosed = 0u32;
        group.bench_function("prose_keystroke_5k", |b| {
            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    let t = Instant::now();
                    let u = s.apply_edit(Edit { start_utf16: base, len_utf16: 0, replacement: "x".into() });
                    let dt = t.elapsed();
                    assert!(u.pending_from_line.is_none(), "prose keystroke must not cascade");
                    total += dt;
                    stats.samples.push(dt);
                    if diagnosed < 3 {
                        eprintln!(
                            "spanlight/prose diag: {:?}, lines_processed={}, lines_changed={}",
                            dt,
                            s.last_pass_processed(),
                            u.lines.len()
                        );
                        diagnosed += 1;
                    }
                    let _ = s.apply_edit(Edit { start_utf16: base, len_utf16: 1, replacement: String::new() });
                }
                total
            })
        });
    }

    // Profile 2: typing inside an existing swift fence (same steady-state
    // insert/delete pattern).
    {
        let mut s = ready_session(&text);
        // Line 13 is inside the first fence (heading, blank, 10 paras, fence open, import).
        let base = line_start_utf16(&text, 13) + 1;
        let mut stats = Stats::new("fence-interior");
        group.bench_function("fence_interior_keystroke_5k", |b| {
            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    let t = Instant::now();
                    let _ = s.apply_edit(Edit { start_utf16: base, len_utf16: 0, replacement: "y".into() });
                    let dt = t.elapsed();
                    total += dt;
                    stats.samples.push(dt);
                    let _ = s.apply_edit(Edit { start_utf16: base, len_utf16: 1, replacement: String::new() });
                }
                total
            })
        });
    }

    // Profile 3: worst case — toggling a fence open/closed near the top.
    // Timed portion is the caret-blocking first call; the drain runs
    // untimed, as it would on the async path.
    {
        let mut s = ready_session(&text);
        let base = line_start_utf16(&text, 40);
        let mut stats = Stats::new("fence-toggle-first-call");
        group.bench_function("fence_toggle_first_call_5k", |b| {
            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    let t = Instant::now();
                    let mut u = s.apply_edit(Edit { start_utf16: base, len_utf16: 0, replacement: "```\n".into() });
                    let dt = t.elapsed();
                    total += dt;
                    stats.samples.push(dt);
                    while u.pending_from_line.is_some() {
                        u = s.continue_highlight(DEFAULT_LINE_BUDGET);
                    }
                    let mut u = s.apply_edit(Edit { start_utf16: base, len_utf16: 4, replacement: "".into() });
                    while u.pending_from_line.is_some() {
                        u = s.continue_highlight(DEFAULT_LINE_BUDGET);
                    }
                }
                total
            })
        });
    }

    group.finish();
}

criterion_group!(benches, bench_keystrokes);
criterion_main!(benches);
