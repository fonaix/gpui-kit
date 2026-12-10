# GPUI Kit-only compatibility probe

This is a separate Cargo workspace whose only dependency is GPUI Kit. It declares
`extern crate gpui_kit as gpui;`, the crate alias required by standalone GPUI's
official macros. It exercises Action and IntoElement derives, `actions!` and the
test attribute without a direct GPUI dependency.

Run `cargo test --manifest-path tests/fixtures/kit-only/Cargo.toml` for the
standalone backend. Fast is an upstream optional backend and does not provide
NyaTerm's native overlay extensions; this fork does not claim Fast acceptance.
