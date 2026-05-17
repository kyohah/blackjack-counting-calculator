# Contributing

Thanks for considering a contribution! Please read this short guide before
opening a PR.

## Code of Conduct

This project follows the [Contributor Covenant 2.1](CODE_OF_CONDUCT.md).
Be kind.

## Before opening a PR

1. **Open an issue first** for anything bigger than a typo / one-line fix
   so we can agree on the approach.
2. **Run the full test + lint suite** locally:
   ```bash
   cargo test --workspace
   cargo fmt --check
   cargo clippy --workspace -- -D warnings
   ```
3. **Add tests** for new behavior. TDD is preferred — write the test
   first, watch it fail, then implement.

## License of contributions

By submitting a PR you agree that your contribution is licensed under
**GNU AGPL-3.0-or-later** (the same license as the project). No CLA is
required; the project relies on the inbound = outbound model.

If your employer holds copyright on work you contribute during work hours,
please obtain their permission before submitting.

## Style

- **Rust 2024 edition** (`rust-version = "1.94"`).
- `unsafe_code = "forbid"` is enforced at the workspace level.
- `clippy::pedantic` is `warn`-level — fix or `#[allow]` with justification.
- Prefer `Result` over panic for fallible API. `unwrap()` is `warn`.
- Public docs (rustdoc) in English; inline comments may be English or
  Japanese.

## Areas that need help

- Filling in `NaiveSolver` methods that currently `unimplemented!()` —
  `ev_stand` (dealer distribution), `ev_hit` (subtree recursion),
  `pre_round_ev` (full enumeration). See module docs in
  `crates/blackjack-solver/src/reference.rs`.
- More rule presets (Spanish 21, Switch, …) on the `Rule` builder.
- Additional `proptest` invariants on `Rule` / `GameState`.
- Documentation: usage examples per preset, more rustdoc, FAQ.

## Releasing (maintainer only)

1. Bump version in the relevant `crates/*/Cargo.toml`.
2. Update `CHANGELOG.md`.
3. `cargo publish -p blackjack-evaluator` (depends-on must publish first).
4. `cargo publish -p blackjack-solver`.
5. `git tag vX.Y.Z && git push --tags`.
