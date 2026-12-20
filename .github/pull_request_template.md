## Summary

<!-- Describe what this PR changes and why. -->

Closes #

## Type of Change

- [ ] Bug fix (`fix`)
- [ ] New feature (`feat`)
- [ ] Performance or memory improvement (`perf`)
- [ ] UI, theme, or icon update (`style` / `feat(ui)`)
- [ ] Translation or RTL update (`i18n`)
- [ ] Documentation (`docs`)
- [ ] Refactor or chore (`refactor` / `chore`)

## Checklist

- [ ] Title follows Conventional Commits (e.g., `fix(hook): ...`, `feat(ui): ...`)
- [ ] `cargo test --workspace` passes locally
- [ ] Changes stay minimal and focused on one task
- [ ] **If UI changed:** verified in both Light and Dark modes (and RTL if layout/copy changed)
- [ ] **If user-facing text changed:** updated all 13 languages in `src/i18n.rs`
- [ ] **If `crates/hook/` changed:** kept FFI entrypoints wrapped in `catch_unwind` with clean Windows fallback
- [ ] **If menu/shell hot path changed:** no added blocking work or unnecessary memory overhead

## Screenshots / Benchmarks (optional)

<!-- Add before/after screenshots for UI changes or release-mode timings for performance changes. -->
