# Contributing

This is a personal study lab. Issues and pull requests are welcome, under these rules:

1. **No game content and no third-party code.** Never add art, maps, sounds, texts, data or code of the game, or
   code copied from other projects. Describe behaviour in your own words in a specification and write the Rust from
   it. See [NOTICE.md](NOTICE.md).
2. **Specification first.** A change to a format, message or game rule starts in `ESPECIFICACOES/` (Brazilian
   Portuguese), then the code and its tests.
3. **English** for code, identifiers, comments, tests, command-line options and commit messages. Player-facing text
   goes only in `retro_game::texts` (Brazilian Portuguese).
4. **No `unsafe`** (`unsafe_code = "forbid"` in the workspace).
5. **Tests with synthetic data only.** Tests against real files or an external server stay behind environment
   variables and pass when they are not set.
6. Before each commit:

   ```sh
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

7. One focused change per commit, with a short message in English saying what changed and why.

By contributing you agree that your contribution is licensed under the MIT license of this repository.
