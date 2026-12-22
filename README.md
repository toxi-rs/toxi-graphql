# toxi-graphql

Mounts a Juniper GraphQL endpoint, and its playground, on a Toxi router.

```toml
[dependencies]
toxi-graphql = "4"
```

Through the facade it is the `graphql` feature, which left `default` in
4.0.0:

```toml
toxi = { version = "4", features = ["graphql"] }
```

```rust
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

`mount` puts the endpoint at `/graphql`: `POST` executes a query or a batch,
`GET` serves the playground. `mount_at` takes a different path. Execution
goes through `spawn_blocking`, because Juniper's executor is synchronous and
running it inline would hold a Tokio worker for the length of the query.

## Your own schema

`create_handler` serves a small built-in schema (`apiVersion`,
`healthCheck`, `addTodo`), which is only useful for checking the endpoint
is wired up. `GraphQLHandler` is generic over the root types, so the
schema you mount is the one you wrote, over your own context type:

```rust
use juniper::{EmptySubscription, RootNode};
use toxi_graphql::GraphQLHandler;

struct Blog { posts: Vec<String> }
impl juniper::Context for Blog {}

struct Query;

#[juniper::graphql_object(Context = Blog)]
impl Query {
    fn posts(ctx: &Blog) -> Vec<String> { ctx.posts.clone() }
    fn post_count(ctx: &Blog) -> i32 { ctx.posts.len() as i32 }
}

let schema = RootNode::new(
    Query,
    juniper::EmptyMutation::<Blog>::new(),
    EmptySubscription::<Blog>::new(),
);

let handler = GraphQLHandler::with_context(schema, || Blog {
    posts: load_posts(),
});
handler.mount(app.router_mut())?;
```

Nothing in the context has to come from this crate. Juniper's
`impl juniper::Context for Blog` is the only requirement, and it is
Juniper's, not Toxi's. `GraphQLHandler::new` is the shorter form for a
context that implements `Default`, and `with_context_factory` swaps the
factory on an existing handler.

This crate's own `Context` stays available for applications that want it:
it carries typed values by key and, with the `database` feature, a
`toxi-db` `Database`. It is one option, not the required one.

## Resolver extensions

`ResolverRegistry<C>` runs hooks either side of execution, over whatever
context type the schema uses:

```rust
struct Trace;

impl toxi_graphql::ResolverExtension<Blog> for Trace {
    fn before_execute(&self, request: &str, _ctx: &Blog) {
        tracing::debug!(%request, "graphql");
    }
}

let mut registry = ResolverRegistry::new();
registry.register(Trace);
let handler = handler.with_extensions(registry);
```

[Docs](https://rust-toxi.dev/docs/toxi-graphql) ·
[Repo](https://github.com/toxi-rs/toxi-graphql) ·
[Changelog](https://github.com/toxi-rs/toxi-graphql/blob/main/CHANGELOG.md)
