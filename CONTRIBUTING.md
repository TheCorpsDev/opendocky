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
