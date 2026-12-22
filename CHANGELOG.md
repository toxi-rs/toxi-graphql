# Changelog: `toxi-graphql`

Per-crate history extracted from the monolith changelog
([toxi-rs/toxi-graphql](https://github.com/toxi-rs/toxi-graphql/blob/main/CHANGELOG.md)),
which remains the full documentation hub.

## 4.0.0 - 2026-12-18

### Fixed

- The crate could not serve an application's own schema. `GraphQLHandler`
  was typed on this crate's `QueryRoot`, `MutationRoot` and `Context`, so
  passing any other root was a compile error and the only schema that
  could reach HTTP was the built-in `apiVersion` / `healthCheck` /
  `addTodo` one. `GraphQLHandler<Q, M, Sub>` is now generic over the root
  types, with the context taken from the query root, and mounts any
  Juniper schema.

### Added

- `GraphQLHandler::with_context`, taking a schema and a per-request
  context factory, for contexts that have no `Default`.
- `GraphQLHandler::with_extensions`, which attaches a `ResolverRegistry`
  that the handler runs on every request.

### Changed

- `ResolverExtension` is `ResolverExtension<C>` and `ResolverRegistry` is
  `ResolverRegistry<C>`, so extensions work against the application's own
  context type rather than this crate's. The hooks are handed the raw
  request body; Juniper does not expose the parsed query text.
- Registered extensions now run. They were a registry nothing consulted.
- `GraphQLHandler::new` keeps its shape and requires the context to
  implement `Default`. `create_handler` and `schema::create_schema` are
  unchanged and now return one schema among many rather than the only
  one.
- Needs toxi-core 4 and toxi-db 4.

## 3.1.1 - 2026-09-25

- **toxi-graphql** (`3.1.1`): query execution runs in `spawn_blocking`
  instead of on the async worker, so CPU-bound Juniper execution no longer
  stalls unrelated connections.
