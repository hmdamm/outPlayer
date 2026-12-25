## What changes for the user

<!-- One or two sentences. Link the issue if there is one: Fixes #123 -->

## How it was tested

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets --all-features -- -D warnings`
- [ ] `cargo test`
- [ ] `cargo test --features e2e --test e2e -- --test-threads=1`
- [ ] Tried by hand on: <!-- e.g. Fedora 45, GNOME Wayland, Intel Iris Xe -->

## Checklist

- [ ] One topic only
- [ ] `unsafe` stays inside `src/mpv/` with `// SAFETY:` comments
- [ ] Changelog entry under `[Unreleased]`
- [ ] No third-party artwork or assets added
