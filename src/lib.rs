//! GraphQL integration for Toxi.
//!
//! Mounts any [Juniper] schema on a Toxi router, and the GraphQL playground
//! alongside it. The schema, its roots and its context are the
//! application's own types; this crate carries requests to them and
//! serialises what comes back.
//!
//! The only trait your application implements is Juniper's
//! [`juniper::Context`]. There is no Toxi trait to implement, no derive to
//! add and no wrapper type to put your schema inside.
//!
//! ```rust
//! use juniper::{EmptyMutation, EmptySubscription, RootNode};
//! use toxi_core::Router;
//! use toxi_graphql::GraphQLHandler;
//!
//! // Your context. The only trait it implements comes from Juniper.
//! struct Blog {
//!     posts: Vec<String>,
//! }
//! impl juniper::Context for Blog {}
//!
//! struct Query;
//!
//! #[juniper::graphql_object(Context = Blog)]
//! impl Query {
//!     fn posts(ctx: &Blog) -> Vec<String> {
//!         ctx.posts.clone()
//!     }
//!
//!     fn post_count(ctx: &Blog) -> i32 {
//!         ctx.posts.len() as i32
//!     }
//! }
//!
//! let schema = RootNode::new(
//!     Query,
//!     EmptyMutation::<Blog>::new(),
//!     EmptySubscription::<Blog>::new(),
//! );
//!
//! // One context per request, built by this closure.
//! let handler = GraphQLHandler::with_context(schema, || Blog {
//!     posts: vec!["hello".to_string()],
//! })
//! .with_playground(cfg!(debug_assertions));
//!
//! let mut router = Router::new();
//! handler.mount(&mut router).unwrap();
//! ```
//!
//! `mount` registers `POST` on the path, which executes a query or a batch
//! of them. [`GraphQLHandler::mount_at`] takes the path to use instead of
//! `/graphql`.
//!
//! The playground is a second route, `GET` on the same path, and it is off
//! unless [`GraphQLHandler::with_playground`] turns it on. It introspects
//! the whole schema, so it is opt in rather than something a deployment
//! has to remember to take away.
//!
//! Execution runs on [`tokio::task::spawn_blocking`]. Juniper's executor is
//! synchronous, so running it on the async worker would hold that worker
//! for the length of the query and stall every other connection sharing it.
//!
//! Subscriptions need a websocket transport, and nothing here serves one. A
//! schema may declare a subscription root, and queries and mutations
//! against it work; the subscriptions themselves are not reachable over
//! this endpoint.
//!
//! [Juniper]: https://docs.rs/juniper

/// Schema definitions for GraphQL.
pub mod schema;
/// Resolver extension points.
pub mod resolver;
/// GraphQL request context.
pub mod context;

/// Re-export of the built-in schema type.
pub use schema::GraphQLSchema;
/// Re-export of the built-in context type.
pub use context::Context;
/// Re-export of resolver traits and types.
pub use resolver::{ResolverExtension, ResolverRegistry};

use std::sync::Arc;

use http_body_util::BodyExt;
use juniper::{DefaultScalarValue, GraphQLType, RootNode};
use toxi_core::{Router, Result};

/// Serves a Juniper schema over HTTP.
///
/// `Q`, `M` and `Sub` are the application's own root types. The context type
/// comes from the query root, which is where Juniper keeps it.
pub struct GraphQLHandler<Q, M, Sub>
where
    Q: GraphQLType<DefaultScalarValue>,
    M: GraphQLType<DefaultScalarValue, Context = Q::Context>,
    Sub: GraphQLType<DefaultScalarValue, Context = Q::Context>,
{
    schema: Arc<RootNode<'static, Q, M, Sub>>,
    context_factory: Arc<dyn Fn() -> Q::Context + Send + Sync>,
    extensions: Arc<ResolverRegistry<Q::Context>>,
    playground: bool,
}

impl<Q, M, Sub> GraphQLHandler<Q, M, Sub>
where
    Q: GraphQLType<DefaultScalarValue> + Send + Sync + 'static,
    Q::Context: Send + Sync + 'static,
    M: GraphQLType<DefaultScalarValue, Context = Q::Context> + Send + Sync + 'static,
    Sub: GraphQLType<DefaultScalarValue, Context = Q::Context> + Send + Sync + 'static,
    Q::TypeInfo: Send + Sync,
    M::TypeInfo: Send + Sync,
    Sub::TypeInfo: Send + Sync,
{
    /// Serve `schema`, building a fresh default context per request.
    pub fn new(schema: RootNode<'static, Q, M, Sub>) -> Self
    where
        Q::Context: Default,
    {
        Self::with_context(schema, Q::Context::default)
    }

    /// Serve `schema`, building the context per request with `factory`.
    pub fn with_context(
        schema: RootNode<'static, Q, M, Sub>,
        factory: impl Fn() -> Q::Context + Send + Sync + 'static,
    ) -> Self {
        Self {
            schema: Arc::new(schema),
            context_factory: Arc::new(factory),
            extensions: Arc::new(ResolverRegistry::new()),
            playground: false,
        }
    }

    /// Serve the playground on `GET` as well as the endpoint on `POST`.
    ///
    /// Off unless you turn it on. The playground is an introspection UI
    /// over the whole schema, which is not something to put on a public
    /// endpoint by accident, and this crate has no way to tell a
    /// development deployment from a production one: reading an
    /// environment variable would make the safe state depend on that
    /// variable being set, so a fresh production container with nothing
    /// set would serve it. Asking for it is one line, and nothing turns
    /// it on for you.
    ///
    /// ```rust
    /// # use juniper::{EmptyMutation, EmptySubscription, RootNode};
    /// # use toxi_core::Router;
    /// # use toxi_graphql::create_handler;
    /// let handler = create_handler().with_playground(cfg!(debug_assertions));
    /// # let _ = handler;
    /// ```
    pub fn with_playground(mut self, enabled: bool) -> Self {
        self.playground = enabled;
        self
    }

    /// Replace the per-request context factory.
    pub fn with_context_factory(
        mut self,
        factory: impl Fn() -> Q::Context + Send + Sync + 'static,
    ) -> Self {
        self.context_factory = Arc::new(factory);
        self
    }

    /// Replace the resolver extensions run around each request.
    pub fn with_extensions(mut self, extensions: ResolverRegistry<Q::Context>) -> Self {
        self.extensions = Arc::new(extensions);
        self
    }

    /// Mount the GraphQL endpoint at `/graphql`.
    pub fn mount(&self, router: &mut Router) -> Result<()> {
        self.mount_at(router, "/graphql")
    }

    /// Mount the GraphQL endpoint at a custom path.
    pub fn mount_at(&self, router: &mut Router, endpoint: &'static str) -> Result<()> {
        let schema = self.schema.clone();
        let context_factory = self.context_factory.clone();
        let extensions = self.extensions.clone();

        router.post(endpoint, move |req: toxi_core::ToxiRequest| {
            let schema = schema.clone();
            let context_factory = context_factory.clone();
            let extensions = extensions.clone();
            async move {
                let body_bytes = req
                    .into_body()
                    .collect()
                    .await
                    .map_err(|e| {
                        toxi_core::Error::BadRequest(format!("Failed to read body: {e}"))
                    })?
                    .to_bytes();

                let graphql_request: juniper::http::GraphQLBatchRequest =
                    serde_json::from_slice(&body_bytes).map_err(|e| {
                        toxi_core::Error::BadRequest(format!("Invalid GraphQL request: {e}"))
                    })?;

                let body_text = String::from_utf8_lossy(&body_bytes).into_owned();
                let context = (context_factory)();
                extensions.notify_before(&body_text, &context);

                // Execute the query off the async worker. Juniper execution
                // is synchronous and CPU-bound, so running it inline would
                // block the Tokio worker for the full query duration and
                // stall unrelated connections sharing that worker. The
                // response borrows the request, with the consequence that
                // it is resolved to owned JSON before crossing back. The
                // context comes back out so the after hooks can see it.
                let (value, context) = tokio::task::spawn_blocking(move || {
                    let response = graphql_request.execute_sync(&schema, &context);
                    let json = serde_json::to_value(&response).map_err(|e| e.to_string());
                    (json, context)
                })
                .await
                .map_err(|e| {
                    toxi_core::Error::InternalServerError(format!("GraphQL execution failed: {e}"))
                })?;

                let value = value.map_err(toxi_core::Error::InternalServerError)?;
                extensions.notify_after(&body_text, &context);

                // Annotated because `?` only constrains E to `From<Error>`,
                // which leaves it ambiguous.
                Ok::<_, toxi_core::Error>(toxi_core::ToxiResponse::json(value))
            }
        });

        // No route at all rather than a route that refuses: an endpoint
        // that answers GET differently is itself a hint there is one.
        if self.playground {
            router.get(endpoint, move |_req: toxi_core::ToxiRequest| {
                let endpoint = endpoint;
                async move {
                    let html = juniper::http::playground::playground_source(endpoint, None);
                    Ok::<_, toxi_core::Error>(toxi_core::ToxiResponse::html(html))
                }
            });
        }

        Ok(())
    }
}

/// Handler for the small built-in schema in [`schema`].
pub fn create_handler() -> GraphQLHandler<
    schema::QueryRoot,
    schema::MutationRoot,
    juniper::EmptySubscription<Context>,
> {
    GraphQLHandler::new(schema::create_schema())
}

/// The README is compiled by `cargo test --doc`, so an example that stops
/// compiling fails the build rather than the reader.
#[cfg(doctest)]
mod prose {
    #[doc = include_str!("../README.md")]
    pub struct Readme;
}

#[cfg(test)]
mod tests {
    use super::{create_handler, schema, Context};

    #[test]
    fn create_handler_initializes() {
        let _handler = create_handler();
    }

    #[test]
    fn handler_accepts_custom_context_factory() {
        let _handler = create_handler().with_context_factory(|| {
            let mut ctx = Context::new();
            ctx.insert_extension("request_id".to_string(), "abc".to_string());
            ctx
        });
    }

    async fn get_graphql(handler_playground: bool) -> toxi_core::Result<toxi_core::ToxiResponse> {
        let mut router = toxi_core::Router::new();
        create_handler()
            .with_playground(handler_playground)
            .mount(&mut router)
            .expect("mount");

        let req = hyper::Request::builder()
            .method("GET")
            .uri("/graphql")
            .body(toxi_core::Body::default())
            .expect("a GET with an empty body is valid");
        router.handle(req).await
    }

    #[tokio::test]
    async fn the_playground_is_not_served_unless_it_is_asked_for() {
        match get_graphql(false).await {
            Err(toxi_core::Error::MethodNotAllowed(_)) => {}
            Err(other) => panic!("expected GET to be unrouted, got {other:?}"),
            Ok(response) => panic!("GET was answered with {}", response.status()),
        }
    }

    #[tokio::test]
    async fn the_playground_is_served_once_it_is() {
        let response = get_graphql(true).await.expect("the playground route answers");
        assert_eq!(response.status(), 200);
    }

    #[test]
    fn graphql_batch_request_executes() {
        let schema = schema::create_schema();
        let context = Context::new();
        let payload = r#"[{"query":"{ apiVersion }"},{"query":"{ healthCheck }"}]"#;
        let batch: juniper::http::GraphQLBatchRequest =
            serde_json::from_str(payload).expect("valid batch payload");
        let response = batch.execute_sync(&schema, &context);
        let json = serde_json::to_value(response).expect("serialize response");
        assert!(json.is_array());
    }
}
