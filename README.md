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

## The schema is fixed

This is the part to know before you depend on it. `GraphQLHandler::new` is
typed on this crate's own `QueryRoot` and `MutationRoot`, so you cannot pass
your own. What you get is `apiVersion`, `healthCheck` and an `addTodo`
mutation that formats a string. There is no way to add a type or a resolver
from outside the crate.

The extension points that do work are `Context`, which carries typed values
and, with the `database` feature, a `Database`, and `ResolverRegistry`,
which runs hooks before and after execution. Neither lets you define a
field.

Use this if you want the plumbing and intend to fork or extend the crate.
If you want to serve your own schema today, use Juniper directly and mount
it on a Toxi route yourself.

[Docs](https://rust-toxi.dev/docs/toxi-graphql) ·
[Repo](https://github.com/toxi-rs/toxi-graphql) ·
[Changelog](https://github.com/toxi-rs/toxi-graphql/blob/main/CHANGELOG.md)
