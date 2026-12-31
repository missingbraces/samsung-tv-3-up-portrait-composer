# Contributor instructions

Use short, simple sentences in prose. Do not use em dashes or semicolons in prose.

Read docs/SPEC.md and docs/ARCHITECTURE.md before changing behavior. Keep facts, assumptions, recommendations, and open questions distinct in architecture discussions.

The app is native Rust. Keep photo processing in the shared engine. Keep canvas geometry independent of UI sizing. Do not modify supplied photographs. Do not commit personal photos, generated outputs, local history, or absolute user paths.

Use safe Rust. Preserve bounded image decoding, queues, and texture caches. Do not block the UI thread on full image processing. Preserve EXIF-aware portrait validation, no-clobber output publication, and history schema compatibility.

Run cargo fmt --all --check, cargo clippy --locked --all-targets -- -D warnings, and cargo test --locked --all-targets before handoff. Test meaningful behavior rather than mirroring implementation. Follow docs/EVALUATION.md for renderer and export changes.

Document requirement changes and assumptions. Turn concrete user-reported defects into regression cases. Do not change evaluation baselines to conceal failures. Report platform validation limits honestly.
