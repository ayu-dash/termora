# Development Setup

## Toolchain
- Rust (stable) via [rustup](https://rustup.rs/)
- Components: `rustfmt`, `clippy`

```bash
rustup component add rustfmt clippy
```

## Build & checks
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-features
cargo test --workspace --all-features
cargo run -p termora
```

## System dependencies
To be documented once the GUI and rendering stack is selected and verified (see ADR-001, ADR-005). Do not assume GTK4 packages are required until the dependency is adopted.
