# Changelog: `toxi-graphql`

Per-crate history extracted from the monolith changelog
([toxi-rs/toxi-graphql](https://github.com/toxi-rs/toxi-graphql/blob/main/CHANGELOG.md)),
which remains the full documentation hub.

## 4.0.0 - 2026-12-18

Serves any Juniper schema with a per-request context, and builds without database support unless you ask for it.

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

- **Breaking:** the `database` feature is off by default, so a default build does not compile `toxi-db` or sqlx. Turn it on for `Context::with_database`; through the facade it comes with `database`.
- juniper is built without its `bson` feature, so the MongoDB `ObjectId` and `UtcDateTime` scalars are not compiled. A schema that uses them adds `juniper = { version = "0.15", features = ["bson"] }` to its own manifest. The `chrono`, `url`, `uuid` and schema language support are unchanged.
- Dependencies the crate did not use are gone (`async-trait`, `serde`, `thiserror`, `chrono`, `futures`), tokio is taken with `rt` only, and hyper is a test dependency.
- **Breaking:** the playground is no longer served on `GET`. Call
  `with_playground()` where you want it, and leave it off in production.
- **Breaking:** `GraphQLHandler` is generic over the query, mutation and
  subscription roots. Code that named the bare type writes
  `GraphQLHandler<Query, Mutation, Subscription>` or lets it be inferred
  from `GraphQLHandler::new(schema)`.
- **Breaking:** `ResolverExtension<C>` and `ResolverRegistry<C>` are generic
  over your context type. Add the type parameter to your impls. Hooks
  receive the raw request body.
- **Breaking:** `GraphQLHandler::new` requires the context to implement
  `Default`. Use `with_context` for a context that cannot.
- Requires toxi-core 4 and toxi-db 4.
- The minimum supported Rust version is now 1.89.

### Fixed

- An application can serve its own schema. In 3.x the handler was typed on
  the crate's own roots and context, so any other schema was a type error.
- The resolver registry runs; the 3.x handler never consulted it.

## 3.1.1 - 2026-09-25

- **toxi-graphql** (`3.1.1`): query execution runs in `spawn_blocking`
  instead of on the async worker, so CPU-bound Juniper execution no longer
  stalls unrelated connections.
