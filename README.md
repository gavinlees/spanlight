# spanlight

Incremental, FFI-friendly syntax highlighting for text editors: feed it edits,
get back styled spans for **only the lines whose highlighting changed**, with
UTF-16 offsets ready for `NSAttributedString`/`NSRange` (or any UTF-16-addressed
text system, e.g. Android/JVM). Markdown-rooted, with embedded fenced-code
language highlighting, powered by [syntect].

Built for MDEditor's native editors; designed so any frontend — Swift via
UniFFI today, Kotlin/desktop later — shares one highlighter.

```rust
use spanlight::{Session, Edit, ThemeSpec, ThemeRule};

let mut session = Session::new(theme_spec);           // markdown root grammar
let update = session.set_text("# Hello\n```rust\nfn main() {}\n```\n");
// update.lines: [LineSpans { line, line_start_utf16, spans: [Span { start_utf16, len_utf16, style_id }] }]
// session.style_table()[style_id]: Style { fg: [u8;4], bold, italic, monospace }

let update = session.apply_edit(Edit { start_utf16: 3, len_utf16: 0, replacement: "x".into() });
// typical keystroke: exactly one LineSpans back

if let Some(_line) = update.pending_from_line {
    // the edit cascaded (e.g. ``` opened a fence): drain the rest off the
    // latency-critical path, a budget of lines per call
    let mut u = session.continue_highlight(128);
    while u.pending_from_line.is_some() { u = session.continue_highlight(128); }
}
```

## Design

- **Line-state incrementality.** syntect highlights as a per-line fold over two
  small states (`ParseState`, scope stack). spanlight snapshots both at every
  line boundary; an edit re-highlights forward from its first line and stops as
  soon as the exit state converges with the next line's cached entry state — a
  prose keystroke re-highlights one line regardless of document size.
- **Budgeted worst cases.** Edits that re-scope everything below them (fence
  toggles) are capped per call (`DEFAULT_LINE_BUDGET` = 48 lines; tune per
  device with `set_line_budget`); the update carries `pending_from_line` and
  `continue_highlight` resumes with the same convergence rule. Edits arriving
  mid-drain merge into the dirty frontier.
- **Measured** (M-series MacBook Air, 4.5k-line markdown doc, release build):
  prose keystroke ≈ 85 µs p95 (1 line re-processed), keystroke inside a code
  fence ≈ 140 µs p95, worst-case budgeted first call (fence toggle re-scoping
  prose) ≈ budget × ~55 µs/line.
- **Compact spans over FFI.** Styles are interned; a span is three integers
  (`start_utf16`, `len_utf16`, `style_id`). The style table is fetched once and
  again only after `set_theme`. `monospace` on a style marks raw/code regions so
  frontends can switch fonts. UTF-8→UTF-16 conversion happens inside, on
  changed lines only.
- **Themes are inputs, not assets.** `ThemeSpec` is a list of scope-selector
  rules (fg color, bold, italic) plus a default foreground; build it from your
  app's palette. `hue_rotate` helps derive extra syntax colors from a small
  token set.

## Grammar assets

`assets/syntaxes/` vendors 42 Sublime Text grammars — most pinned at bat's
syntect-compatible revision with bat's compatibility patches applied, plus a
handful of hand-authored/community additions — see `assets/syntaxes/NOTICE`
for the full manifest, provenance, and per-grammar licenses. The vendored
Markdown grammar is additionally patched (marked `spanlight:`) to embed
swift/css/html/yaml/toml fences, which upstream omits. Unknown fence languages
degrade to unstyled monospace.

Grammars compile offline into `assets/syntaxes.packdump` (~150 KB), embedded
via `include_bytes!`. After changing grammars:

```bash
cargo run --features assets-build --bin pack-assets
```

## Testing

```bash
cargo test                               # unit + property + golden tests
UPDATE_GOLDEN=1 cargo test --test golden # regenerate the golden snapshot
cargo bench                              # keystroke latency on a 5k-line doc
```

The property tests (`tests/incremental.rs`) assert that any edit sequence,
under any budget (including 1), leaves the session span-identical to a fresh
highlight of the final text. The golden test doubles as the regex-backend
tripwire (below).

## Regex backend

Built with syntect's pure-Rust `regex-fancy` backend: no C dependencies, easy
cross-compilation (iOS/Android). A few exotic grammar constructs behave
differently than under oniguruma; the curated set is covered by golden tests.
If a grammar misbehaves, switch `Cargo.toml` to the `regex-onig` feature — a
one-line change at the cost of a C build dependency.

## Status / roadmap

Extracted from MDEditor once its native-editor consumer landed and the API
stabilized. Potential enhancements: rope-backed document for very large files,
configurable root grammar (currently Markdown), span diffing hints, `uniffi`
feature flag exposing bindings directly from this crate.

CI runs `cargo test` + `cargo clippy` on {macos-14, ubuntu-latest}, stable +
MSRV (1.85 — tracks `rust-version` in Cargo.toml; bumped from an earlier 1.70
as transitive dev-dependencies drifted past it), plus a `pack-assets` +
`git diff --exit-code` job proving the checked-in dump matches the grammars.

## License

MIT (see `LICENSE`). Vendored grammars carry their own permissive licenses
(`assets/syntaxes/NOTICE`).

[syntect]: https://github.com/trishume/syntect
