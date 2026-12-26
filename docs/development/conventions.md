# Conventions

Read this before writing code, a commit or a text that users see.

## Code

- Code, comments and documentation are in simple English. A comment says why, not what.
- `npm run format` formats everything (Prettier and `cargo fmt`).
- The name of a test is a sentence that must be true: `a_source_that_cannot_be_read_leaves_the_target_alone`.
- Never have two files whose names differ only in upper and lower case. Windows loads the wrong one.
- In the menus of `App.svelte`, do not use `x` or `n` after an `await`: they may belong to another tab by then.
- Dragging inside the app uses pointer events, not the drag and drop of HTML.

## Commits

[Conventional Commits](https://www.conventionalcommits.org) in English, such as `fix(ftp): do not hang on empty files`.
The title has at most 50 characters. One commit does one thing. What users notice also goes into `CHANGELOG.md`.

## Texts and translations

The English text is the key. Wrap it in `t('...')` in TypeScript or `t!("...")` in Rust, and add the Vietnamese one to
`src/locales/vi.json`. `npm run locales` lists what is missing or no longer used. Adding a language is described in
[CONTRIBUTING.md](../../CONTRIBUTING.md#add-a-language).
