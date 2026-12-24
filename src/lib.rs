#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

mod extract;
mod problem;
mod response;
mod schema;

use std::collections::HashSet;

pub use aide;
use aide::{
    axum::ApiRouter,
    openapi::{Info, OpenApi, SecurityScheme},
    operation::OperationOutput,
    transform::TransformOperation,
};
use axum::Router;
pub use extract::{Body, Path, Query};
pub use problem::{FieldError, Problem};
pub use response::Created;
pub use schemars;
use schemars::{SchemaGenerator, generate::SchemaSettings};

/// Builds a router together with its OpenAPI 3.1 document.
#[must_use]
pub struct Api {
    info: Info,
    security_schemes: Vec<(String, SecurityScheme)>,
}

impl Api {
    /// `version` is the version of your API, not of OpenAPI.
    pub fn new(title: impl Into<String>, version: impl Into<String>) -> Self {
        Self::from_info(Info {
            title: title.into(),
            version: version.into(),
            ..Default::default()
        })
    }

    /// Like [`Api::new`], with every field of the document's `info` block.
    pub fn from_info(info: Info) -> Self {
        Self {
            info,
            security_schemes: Vec::new(),
        }
    }

    /// Declares a way to authenticate. Use `name` in [`document_auth`].
    pub fn security_scheme(mut self, name: impl Into<String>, scheme: SecurityScheme) -> Self {
        self.security_schemes.push((name.into(), scheme));
        self
    }

    /// Builds the router and its document.
    ///
    /// Routes must be created inside `routes`: aide collects schemas in
    /// thread-local state while they are registered.
    ///
    /// # Panics
    ///
    /// - Two operations share an id. Generated clients use ids as function names.
    /// - A route uses a security scheme that was not declared.
    /// - The schema of a request type is not valid.
    pub fn build<S>(self, routes: impl FnOnce() -> ApiRouter<S>) -> (Router<S>, OpenApi)
    where
        S: Clone + Send + Sync + 'static,
    {
        aide::generate::in_context(|ctx| {
            // aide defaults to draft 07, but OpenAPI 3.1 uses 2020-12
            ctx.schema = SchemaGenerator::new(SchemaSettings::draft2020_12().with(|s| {
                s.definitions_path = "#/components/schemas/".into();
            }));
        });
        aide::generate::on_error(|err| tracing::error!("OpenAPI generation: {err}"));

        let schemes: HashSet<_> = self
            .security_schemes
            .iter()
            .map(|(name, _)| name.clone())
            .collect();
        let mut api = OpenApi {
            info: self.info,
            ..Default::default()
        };
        let router = routes().finish_api_with(&mut api, |api| {
            self.security_schemes
                .into_iter()
                .fold(api, |api, (name, scheme)| {
                    api.security_scheme(&name, scheme)
                })
        });

        let mut ids = HashSet::new();
        for (path, method, op) in api.operations() {
            if let Some(id) = &op.operation_id {
                assert!(
                    ids.insert(id),
                    "duplicate operation id {id:?} on {method} {path}"
                );
            }
            for name in op.security.iter().flat_map(|req| req.keys()) {
                assert!(
                    schemes.contains(name),
                    "undeclared security scheme {name:?} on {method} {path}"
                );
            }
        }

        (router, api)
    }
}

/// Names an operation. `id` becomes the function name in generated clients.
pub fn docs(
    id: &'static str,
    tag: &'static str,
    summary: &'static str,
) -> impl FnOnce(TransformOperation) -> TransformOperation {
    move |op| op.id(id).tag(tag).summary(summary)
}

/// An `Authorization: Bearer` scheme. `format` is a hint for readers, such as
/// `JWT`.
pub fn bearer(format: &str) -> SecurityScheme {
    SecurityScheme::Http {
        scheme: "bearer".to_string(),
        bearer_format: Some(format.to_string()),
        description: None,
        extensions: Default::default(),
    }
}

/// Documents that every route in `router` needs the security scheme `name`, and
/// that it answers 401 without it.
///
/// **This only affects the docs.** Add the middleware that checks the
/// credentials to the same router.
pub fn document_auth<S>(router: ApiRouter<S>, name: &str) -> ApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    router.with_path_items(|mut item| {
        let path = item.inner_mut();
        let ops = [
            &mut path.get,
            &mut path.put,
            &mut path.post,
            &mut path.delete,
            &mut path.options,
            &mut path.head,
            &mut path.patch,
            &mut path.trace,
        ];
        for op in ops.into_iter().flatten() {
            let unauthorized = aide::generate::in_context(|ctx| {
                Problem::operation_response(ctx, op).expect("Problem documents its response")
            });
            extract::add_response(op, 401, unauthorized, "Missing or invalid credentials");
        }
        item.security_requirement(name)
    })
}
