//! Compiles assets/syntaxes/*.sublime-syntax into assets/syntaxes.packdump.
//!
//! Run after adding/patching grammars:
//!   cargo run --features assets-build --bin pack-assets

use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = root.join("assets/syntaxes.packdump");

    // `add_from_folder` records the folder path it was given inside the
    // SyntaxSet (`path_syntaxes`), which then gets serialized into the dump.
    // cd into the crate root and scan with a relative path so the dump is
    // independent of the absolute checkout location — otherwise it differs
    // between machines/CI runners and a `git diff --exit-code` drift check
    // against the checked-in dump never converges.
    std::env::set_current_dir(root)
        .unwrap_or_else(|e| panic!("failed to cd to {}: {e}", root.display()));
    let syntax_dir = Path::new("assets/syntaxes");

    let mut builder = syntect::parsing::SyntaxSetBuilder::new();
    builder
        .add_from_folder(syntax_dir, true) // true: newline-inclusive lines
        .unwrap_or_else(|e| panic!("failed to load grammars from {}: {e}", syntax_dir.display()));
    let set = builder.build();

    let names: Vec<&str> = set.syntaxes().iter().map(|s| s.name.as_str()).collect();
    let bytes = syntect::dumps::dump_binary(&set);
    std::fs::write(&out, &bytes)
        .unwrap_or_else(|e| panic!("failed to write {}: {e}", out.display()));

    println!("packed {} syntaxes ({} bytes): {}", names.len(), bytes.len(), names.join(", "));
    assert!(
        names.iter().any(|n| n.contains("Markdown")),
        "Markdown grammar missing — the root syntax is required"
    );
}
