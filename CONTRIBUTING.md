# Contributing to Outplayer

Thanks for contributing to Outplayer. Bug reports, fixes, and feature improvements are welcome.

## Development Setup

Install GTK 4 (`>= 4.10`) and libmpv (`>= 0.35`) development packages, plus Rust stable:

```sh
cargo test
xvfb-run -a -s "-screen 0 1920x1080x24" \
  env GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 \
  cargo test --features e2e --test e2e -- --test-threads=1
```

## Before Opening a Pull Request

- `cargo fmt --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo test`
- `cargo deny check`
- Keep `unsafe` confined strictly to `src/mpv/` with `// SAFETY:` comments.
- Avoid `.unwrap()` / `.expect()` on runtime paths.
- Follow Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`).
- Update `CHANGELOG.md` under `[Unreleased]`.

All contributions are licensed under [GPL-3.0-or-later](LICENSE).
