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
cargo run -p termora -- --help
```

## System dependencies
- **GTK4 (default `gui` feature):** GTK4 development/runtime libraries are required to build/run the GUI. Exact package names vary by distribution; verify availability with `pkg-config --modversion gtk4` and consult your distro packages.
- **Prototypes/spikes:** may require additional dependencies depending on the spike; see `prototypes/README.md` and prototype manifests/notes.

Document additional dependencies as they are adopted and verified (see ADRs).
