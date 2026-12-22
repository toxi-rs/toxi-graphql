//! Hooks that run around GraphQL execution.
//!
//! Generic over the context type, so an extension works with whatever context
//! the application's schema uses.

/// Called either side of a GraphQL request.
pub trait ResolverExtension<C>: Send + Sync {
    /// Called before execution, with the raw request body.
    fn before_execute(&self, _request: &str, _context: &C) {}

    /// Called after execution, with the raw request body.
    fn after_execute(&self, _request: &str, _context: &C) {}
}

/// Extensions a [`GraphQLHandler`](crate::GraphQLHandler) runs on every request.
pub struct ResolverRegistry<C> {
    extensions: Vec<Box<dyn ResolverExtension<C>>>,
}

// Derived Default would demand `C: Default`, which has nothing to do with it.
impl<C> Default for ResolverRegistry<C> {
    fn default() -> Self {
        Self {
            extensions: Vec::new(),
        }
    }
}

impl<C> ResolverRegistry<C> {
    /// Create a new empty resolver registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a resolver extension.
    pub fn register<E: ResolverExtension<C> + 'static>(&mut self, extension: E) {
        self.extensions.push(Box::new(extension));
    }

    /// Notify all extensions before query execution.
    pub fn notify_before(&self, request: &str, context: &C) {
        for extension in &self.extensions {
            extension.before_execute(request, context);
        }
    }

    /// Notify all extensions after query execution.
    pub fn notify_after(&self, request: &str, context: &C) {
        for extension in &self.extensions {
            extension.after_execute(request, context);
        }
    }

    /// Return the number of registered extensions.
    pub fn len(&self) -> usize {
        self.extensions.len()
    }

    /// Return `true` if no extensions are registered.
    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::{ResolverExtension, ResolverRegistry};
    use crate::Context;

    struct Noop;
    impl ResolverExtension<Context> for Noop {}

    #[test]
    fn registry_registers_extensions() {
        let mut registry = ResolverRegistry::new();
        assert!(registry.is_empty());
        registry.register(Noop);
        assert_eq!(registry.len(), 1);

        let ctx = Context::new();
        registry.notify_before("{ healthCheck }", &ctx);
        registry.notify_after("{ healthCheck }", &ctx);
    }
}
