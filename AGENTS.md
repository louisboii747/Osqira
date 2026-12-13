# Osqira development

## Scope and code

- Complete one focused milestone at a time. Get approval before expanding its scope.
- Prefer simple, idiomatic, maintainable Rust. Reuse existing code and dependencies, and add abstractions or crates only when the current milestone needs them.
- Keep documentation concise and aligned with implemented behaviour. Label planned capabilities as planned.

## Workflow

- Use `$rust-best-practices` when writing or refactoring Rust code, and use `$grilling` or `brainstorming` before introducing new modules or protocol handlers.

## Compositor

- Preserve the Linux-gated Smithay and Wayland architecture in `src/main.rs`. Use the existing calloop event loop to handle Winit events, register Wayland clients, and dispatch and flush the Wayland display. Prefer Smithay's re-exports for these integrations.
- Preserve the XDG toplevel handshake. Send the initial configure after a bufferless commit and retain Smithay's acknowledgement check when a client commits a buffer.
- Build on the nested Winit/EGL/GLES rendering path. Prioritise GPU acceleration, low latency and frame pacing at the output's native refresh rate. Avoid unnecessary allocations, blocking work and excessive CPU, GPU or memory use in event dispatch and redraw paths. Preserve correctness and safety when optimising.

## Verification

Run these checks from the repository root after implementation.

```sh
cargo fmt --all -- --check
cargo build --locked
cargo test --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
