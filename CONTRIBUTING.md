# Contributing

## Commit and pull request titles

Commits, pull request titles and merge commit titles follow
[Conventional Commits](https://www.conventionalcommits.org/), in English:

```
type(scope): short description
```

- **Types:** `feat`, `fix`, `chore`, `refactor`, `docs`, `test`, `ci`.
- **Scope:** the part being changed, for example `keys`, `updater`, `engine`, `ui`.
- **Description:** short, imperative, no final period.

Examples: `feat(keys): add now playing key`, `fix(updater): show last check time`.

Commit bodies and pull request descriptions are in English too. Branches are named `type/short-name`,
and every change goes through a pull request to `main`.

## Interface text

The interface is in English and Italian, and identifiers stay in English.

- **Window:** write the English sentence inside `t("…")` and add its Italian translation to
  `app/src/lang/it.ts`. The type checker rejects a sentence with no translation.
- **Engine:** write both next to each other with `tr("italiano", "english")` or
  `tf!("Pagina {n}", "Page {n}")` from `opendocky_core::lang`.
- Never call `t()` in a module-level constant: it would keep the language the app started with.
