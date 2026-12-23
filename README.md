# toxi-graphql

Mounts a [Juniper](https://docs.rs/juniper) GraphQL endpoint, and
optionally its playground, on a Toxi router.

```toml
[dependencies]
toxi-graphql = "4"
```

Through the facade it is the `graphql` feature, which left `default` in
4.0.0:

```toml
toxi = { version = "4", features = ["graphql"] }
```

## Contents

- [The shortest thing that works](#the-shortest-thing-that-works)
- [Serving your own schema](#serving-your-own-schema)
- [The context](#the-context)
- [Where it mounts, and what each method does](#where-it-mounts-and-what-each-method-does)
- [Batching](#batching)
- [The playground](#the-playground)
- [Resolver extensions](#resolver-extensions)
- [This crate's own Context type](#this-crates-own-context-type)
- [Errors](#errors)
- [Subscriptions](#subscriptions)

## The shortest thing that works

```rust,no_run
use toxi_config::Config;
use toxi_core::{Application, Result};
use toxi_graphql::create_handler;

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = Application::new(Config::load().unwrap_or_default());
    create_handler().mount(app.router_mut()).unwrap();
    app.run().await
}
```

`create_handler` serves the small built-in schema in `toxi_graphql::schema`:
a `apiVersion` and `healthCheck` query, and an `addTodo` mutation. It is
there so you can check the endpoint is wired up before you have a schema of
your own. It is not meant to be the schema you ship.

## Serving your own schema

`GraphQLHandler<Q, M, Sub>` is generic over the three root types. The
context type is not a fourth parameter: it is read off the query root, as
`Q::Context`, which is where Juniper keeps it. So the schema you mount is
the one you wrote, over your own context.

**The only trait your application implements is `juniper::Context`.** There
is no Toxi trait, no derive from this crate, and no wrapper to put the
schema inside.

```rust
use juniper::{EmptyMutation, EmptySubscription, RootNode};
use toxi_core::Router;
use toxi_graphql::GraphQLHandler;

struct Blog {
    posts: Vec<String>,
}

// Juniper's trait. Nothing in this crate asks for anything else.
impl juniper::Context for Blog {}

struct Query;

#[juniper::graphql_object(Context = Blog)]
impl Query {
    fn posts(ctx: &Blog) -> Vec<String> {
        ctx.posts.clone()
    }

    fn post_count(ctx: &Blog) -> i32 {
        ctx.posts.len() as i32
    }
}

struct Mutation;

#[juniper::graphql_object(Context = Blog)]
impl Mutation {
    fn publish(text: String) -> juniper::FieldResult<String> {
        Ok(text)
    }
}

let schema = RootNode::new(Query, Mutation, EmptySubscription::<Blog>::new());

let handler = GraphQLHandler::with_context(schema, || Blog {
    posts: vec!["first post".to_string()],
});

let mut router = Router::new();
handler.mount(&mut router).unwrap();
# let _ = EmptyMutation::<Blog>::new();
```

## The context

A fresh context is built for every request, by a factory the handler holds.
There are three ways to give it one.

| Constructor | When | Requires |
|---|---|---|
| `GraphQLHandler::new(schema)` | the context can build itself | `Q::Context: Default` |
| `GraphQLHandler::with_context(schema, factory)` | anything else | nothing |
| `handler.with_context_factory(factory)` | swapping the factory on a handler you already have | nothing |

`with_context` is the one to reach for when the context carries a database
pool, a request-scoped cache or anything else with no sensible `Default`:

```rust
# use juniper::{EmptyMutation, EmptySubscription, RootNode};
# use toxi_graphql::GraphQLHandler;
#[derive(Clone)]
struct Pool(String);

struct Ctx {
    pool: Pool,
}
impl juniper::Context for Ctx {}

struct Query;

#[juniper::graphql_object(Context = Ctx)]
impl Query {
    fn dsn(ctx: &Ctx) -> String {
        ctx.pool.0.clone()
    }
}

let pool = Pool("postgres://localhost/app".to_string());

let schema = RootNode::new(
    Query,
    EmptyMutation::<Ctx>::new(),
    EmptySubscription::<Ctx>::new(),
);

// The closure is `Fn`, so it is called once per request and must not
// consume what it captures. Clone out of the capture.
let handler = GraphQLHandler::with_context(schema, move || Ctx {
    pool: pool.clone(),
});
```

The factory is `Fn() -> Q::Context + Send + Sync + 'static`. It takes no
arguments, so it cannot see the HTTP request: headers, cookies and the
authenticated user are not reachable from inside it. Put what the resolvers
need in the context when you build the handler, or read it in a Toxi
middleware ahead of the endpoint.

## Where it mounts, and what each method does

```rust
# use juniper::{EmptyMutation, EmptySubscription, RootNode};
# use toxi_core::Router;
# use toxi_graphql::GraphQLHandler;
# struct Ctx;
# impl juniper::Context for Ctx {}
# impl Default for Ctx { fn default() -> Self { Ctx } }
# struct Query;
# #[juniper::graphql_object(Context = Ctx)]
# impl Query { fn ok() -> bool { true } }
# let schema = RootNode::new(Query, EmptyMutation::<Ctx>::new(), EmptySubscription::<Ctx>::new());
let handler = GraphQLHandler::new(schema);

let mut router = Router::new();

// POST /graphql, and GET /graphql only if the playground is on
handler.mount(&mut router).unwrap();

// Or somewhere else. The path must be `&'static str`.
handler.mount_at(&mut router, "/api/graphql").unwrap();
```

`mount` is `mount_at(router, "/graphql")`. Both register `POST` on the
path, which reads the body, parses it as a GraphQL request or a batch of
them, executes it and answers `application/json`.

`GET` is a second route on the same path serving the playground, and it is
registered only when [the playground](#the-playground) is turned on.

`mount` and `mount_at` take `&self`, so one handler can be mounted more than
once. Each mount clones the schema, the context factory and the extension
registry behind an `Arc`, so the copies share one schema rather than
duplicating it.

Execution happens inside `tokio::task::spawn_blocking`. Juniper's executor
is synchronous and CPU bound; running it inline would hold a Tokio worker
for the whole query and stall the unrelated connections sharing that worker.

## Batching

The endpoint accepts a single request object or a JSON array of them,
because it deserialises into `juniper::http::GraphQLBatchRequest`. A single
object answers with a single object; an array answers with an array, in the
same order.

```json
[{"query":"{ apiVersion }"}, {"query":"{ healthCheck }"}]
```

answers

```json
[{"data":{"apiVersion":"1.0"}}, {"data":{"healthCheck":true}}]
```

One context is built for the whole batch, not one per element, and the whole
batch runs inside one `spawn_blocking` call.

## The playground

`with_playground(true)` adds a `GET` on the endpoint returning Juniper's
playground HTML, generated by
`juniper::http::playground::playground_source(endpoint, None)`. It is
pointed at the path the handler is mounted on, so a handler at
`/api/graphql` serves a playground that posts to `/api/graphql`.

```rust,ignore
let handler = GraphQLHandler::new(schema).with_playground(cfg!(debug_assertions));
```

It is off unless you ask for it, and with it off no `GET` route is
registered at all. The playground introspects the whole schema, which is
not something to expose by accident, and this crate cannot tell a
development deployment from a production one: reading an environment
variable would put the safe state at the mercy of that variable being set,
so a fresh production container with nothing set would serve it. Turning it
on is one line, and nothing turns it on for you.

## Resolver extensions

`ResolverExtension<C>` runs either side of execution. It is generic over the
context type, so an extension works against whatever context your schema
uses.

```rust
use toxi_graphql::{ResolverExtension, ResolverRegistry};
# use juniper::{EmptyMutation, EmptySubscription, RootNode};
# use toxi_graphql::GraphQLHandler;

struct Blog;
impl juniper::Context for Blog {}
impl Default for Blog {
    fn default() -> Self {
        Blog
    }
}

struct Trace;

impl ResolverExtension<Blog> for Trace {
    fn before_execute(&self, request: &str, _ctx: &Blog) {
        eprintln!("graphql in: {request}");
    }

    fn after_execute(&self, _request: &str, _ctx: &Blog) {
        eprintln!("graphql done");
    }
}

# struct Query;
# #[juniper::graphql_object(Context = Blog)]
# impl Query { fn ok() -> bool { true } }
# let schema = RootNode::new(Query, EmptyMutation::<Blog>::new(), EmptySubscription::<Blog>::new());
let mut registry = ResolverRegistry::new();
registry.register(Trace);
assert_eq!(registry.len(), 1);
assert!(!registry.is_empty());

let handler = GraphQLHandler::new(schema).with_extensions(registry);
```

Both trait methods have default empty bodies, so implement only the one you
want. Extensions run in registration order: `before_execute` for all of them
before execution, `after_execute` for all of them after.

What they are handed is the **raw request body**, as text, not the parsed
query. Juniper does not expose the parsed query document, so if you want the
operation name you parse the body yourself. They are handed `&C`, the
context that was built for this request, and `after_execute` gets the same
context back out of the blocking task, so anything a resolver recorded in it
is visible.

The hooks return nothing. They observe; they cannot refuse a request or
change a response. Use Toxi middleware for that.

`with_extensions` replaces the registry wholesale, so build the registry
first and register everything into it.

## This crate's own Context type

`toxi_graphql::Context` is one option among many, not a requirement. It
carries typed values by key and, with the `database` feature, an optional
boxed `toxi_db::Database`:

```rust
use toxi_graphql::Context;

let mut ctx = Context::new();
ctx.insert_extension("request_id".to_string(), "abc-123".to_string());

assert!(ctx.contains_extension("request_id"));
assert_eq!(
    ctx.get_extension::<String>("request_id").map(String::as_str),
    Some("abc-123")
);

ctx.remove_extension("request_id");
assert!(!ctx.contains_extension("request_id"));
```

`insert_extension` takes anything `'static + Send + Sync`; `get_extension::<T>`
downcasts and gives `None` when the key is missing or the type does not
match. It implements `Default`, so a handler over it can use
`GraphQLHandler::new`.

The `database` feature is on by default and adds the `database` field plus
`Context::with_database`. Turn it off with `default-features = false` if you
do not want `toxi-db` in the dependency graph.

## Errors

| What happened | What the client gets |
|---|---|
| the body could not be read | `Error::BadRequest`, `Failed to read body: ...` |
| the body is not a GraphQL request or batch | `Error::BadRequest`, `Invalid GraphQL request: ...` |
| the blocking task panicked or was cancelled | `Error::InternalServerError`, `GraphQL execution failed: ...` |
| the response could not be serialised | `Error::InternalServerError` |
| a resolver returned an error | 200 with an `errors` array, the GraphQL way |

A field that fails is not an HTTP failure. Juniper puts it in the `errors`
member of a 200 response, which is what a GraphQL client expects.

## Subscriptions

Not served. A subscription needs a persistent transport, normally a
websocket speaking `graphql-transport-ws`, and this crate mounts two HTTP
routes and nothing else.

A schema may still declare a subscription root, and most do not:
`juniper::EmptySubscription::<YourContext>::new()` is the third argument to
`RootNode::new`. Queries and mutations on a schema with a real subscription
root work normally; the subscriptions on it are simply not reachable here.

[Docs](https://rust-toxi.dev/docs/toxi-graphql) ·
[Repo](https://github.com/toxi-rs/toxi-graphql) ·
[Changelog](https://github.com/toxi-rs/toxi-graphql/blob/main/CHANGELOG.md)
