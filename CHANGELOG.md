# Changelog: `toxi-graphql`

Per-crate history extracted from the monolith changelog
([toxi-rs/toxi-graphql](https://github.com/toxi-rs/toxi-graphql/blob/main/CHANGELOG.md)),
which remains the full documentation hub.

## 4.0.0 - 2026-12-18

### Added

- `GraphQLHandler<Q, M, Sub>` serves any Juniper schema, with the context
  type taken from the query root.
- `GraphQLHandler::with_context` takes a per-request context factory, for
  contexts with no `Default`.
- `GraphQLHandler::with_playground` turns on the playground page. It is
  off by default.
- `GraphQLHandler::with_extensions` attaches a `ResolverRegistry` that runs
  on every request.

### Changed

- `ResolverExtension<C>` and `ResolverRegistry<C>` are generic over your
  context type. Hooks receive the raw request body.
- `GraphQLHandler::new` requires the context to implement `Default`.
- Requires toxi-core 4 and toxi-db 4.

## 3.1.1 - 2026-09-25

- **toxi-graphql** (`3.1.1`): query execution runs in `spawn_blocking`
  instead of on the async worker, so CPU-bound Juniper execution no longer
  stalls unrelated connections.
