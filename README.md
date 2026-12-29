# toxi-graphql

Serve a [Juniper](https://docs.rs/juniper) GraphQL schema from a Toxi
router, with an optional playground page for trying queries in the browser.

## Install

```toml
[dependencies]
toxi-graphql = "4"
juniper = "0.15"
```

Or through the facade:

```toml
toxi = { version = "4", features = ["graphql"] }
```

## Quick start

Write a schema with Juniper, give the handler a way to build your context,
and mount it.

```rust
use juniper::{EmptySubscription, RootNode};
use toxi_core::Router;
use toxi_graphql::GraphQLHandler;

struct Blog {
    posts: Vec<String>,
}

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
```

This serves `POST /graphql`. The only trait you implement is Juniper's
`juniper::Context`.

To check the wiring before you have a schema, `create_handler()` mounts a
small built-in one with `apiVersion` and `healthCheck` queries:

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

## Building the context

A new context is built for every request.

| Constructor | Use it when |
|---|---|
| `GraphQLHandler::new(schema)` | your context implements `Default` |
| `GraphQLHandler::with_context(schema, factory)` | it needs something passed in, like a pool |
| `handler.with_context_factory(factory)` | you want to swap the factory on an existing handler |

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

// Called once per request, so clone what it captures.
let handler = GraphQLHandler::with_context(schema, move || Ctx {
    pool: pool.clone(),
});
```

The factory takes no arguments, so it cannot see the HTTP request. If a
resolver needs headers or the signed-in user, read them in middleware in
front of the endpoint.

## Mounting at another path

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

handler.mount(&mut router).unwrap();                    // /graphql
handler.mount_at(&mut router, "/api/graphql").unwrap(); // or your own path
```

One handler can be mounted more than once.

## The playground

```rust,ignore
// `schema` as in the quick start
let handler = GraphQLHandler::new(schema).with_playground(cfg!(debug_assertions));
```

This adds `GET` on the same path, serving Juniper's playground page. It is
off by default because it exposes your whole schema. The line above turns it
on for debug builds only.

## Batching

Send a JSON array of requests and you get an array of results back, in the
same order:

```json
[{"query":"{ apiVersion }"}, {"query":"{ healthCheck }"}]
```

```json
[{"data":{"apiVersion":"1.0"}}, {"data":{"healthCheck":true}}]
```

## Resolver extensions

An extension runs code before and after each request is executed, for
logging or metrics.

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

let handler = GraphQLHandler::new(schema).with_extensions(registry);
```

Both methods are optional. `request` is the raw request body as text.
Extensions only observe; to reject a request, use middleware.

## A ready-made context

If you do not want to write your own, `toxi_graphql::Context` holds typed
values by key, and with the `database` feature (off by default) an optional database handle.

```rust
use toxi_graphql::Context;

let mut ctx = Context::new();
ctx.insert_extension("request_id".to_string(), "abc-123".to_string());

assert_eq!(
    ctx.get_extension::<String>("request_id").map(String::as_str),
    Some("abc-123")
);

ctx.remove_extension("request_id");
assert!(!ctx.contains_extension("request_id"));
```

## Errors

| What happened | Response |
|---|---|
| the body is not a GraphQL request | 400 |
| execution failed inside the server | 500 |
| a resolver returned an error | 200 with an `errors` array |

A failing field is reported the GraphQL way, inside a 200 response.

## Subscriptions

Not served. You can still declare a subscription root, and queries and
mutations on that schema work, but subscriptions are not reachable over
this endpoint.

## Feature flags

| Flag | Default | What it adds |
|---|---|---|
| `database` | off | `Context::with_database`, holding a `toxi_db::Database` |

A default build does not compile `toxi-db` or any database driver. Turn
`database` on when the context should carry the database handle. Through
the facade it comes with the `database` feature.

[Docs](https://rust-toxi.dev/docs/toxi-graphql) ·
[Repo](https://github.com/toxi-rs/toxi-graphql) ·
[Changelog](https://github.com/toxi-rs/toxi-graphql/blob/main/CHANGELOG.md)
