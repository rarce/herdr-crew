## Summary

<!-- Describe what behavior changed and why. -->

## Related issue

<!-- Link an issue if there is one, e.g. Closes #123 -->

## Checks

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --locked -- -D warnings`
- [ ] `cargo clippy --locked --all-targets -- -D warnings`
- [ ] `cargo test --locked`
- [ ] `sh scripts/build.sh`

## Impact callouts

Check any areas touched by this change and describe the impact above:

- [ ] Plugin startup (`startup` / `up` / adoption or restore)
- [ ] Worktree handling
- [ ] Agent hooks, extensions, or app mods (`codex-install`, `pi-install`, `agy-install`, `app-install`)
- [ ] Files written in users' projects or operational memory
- [ ] `README.md`, `docs/design.md`, and `CHANGELOG.md` updated (if user-visible)

## Terminal output or screenshots

<!-- For board or terminal UI changes, include before-and-after output or screenshots. -->
