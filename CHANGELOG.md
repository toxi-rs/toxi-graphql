# Changelog: `toxi-graphql`

Per-crate history extracted from the monolith changelog
([toxi-rs/toxi-graphql](https://github.com/toxi-rs/toxi-graphql/blob/main/CHANGELOG.md)),
which remains the full documentation hub.

## 4.0.0 - 2026-12-18

### Changed

- Needs toxi-core 4 and toxi-db 4. Nothing else changed.

## 3.1.1 - 2026-09-25

- **toxi-graphql** (`3.1.1`): query execution runs in `spawn_blocking`
  instead of on the async worker, so CPU-bound Juniper execution no longer
  stalls unrelated connections.
