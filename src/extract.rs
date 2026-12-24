use aide::{
    generate::GenContext,
    openapi::{MediaType, Operation, ReferenceOr, RequestBody, Response, SchemaObject, StatusCode},
    operation::{
        OperationInput, OperationOutput, ParamLocation, add_parameters, parameters_from_schema,
        set_body,
    },
};
use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, RawPathParams, Request},
    http::{self, request::Parts},
};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{
    problem::Problem,
    schema::{self, Contract},
};

/// JSON request body, validated against the schema of `T`
pub struct Body<T>(pub T);

/// Query string, validated against the schema of `T`. Repeat a name to send a
/// list: `?ids=1&ids=2`.
pub struct Query<T>(pub T);

/// Path parameters, validated against the schema of `T`. `T` is a struct with
/// one field for each parameter in the route.
pub struct Path<T>(pub T);

impl<T, S> FromRequest<S> for Body<T>
where
    T: DeserializeOwned + JsonSchema + 'static,
    S: Send + Sync,
{
    type Rejection = Problem;

    async fn from_request(req: Request, state: &S) -> Result<Self, Problem> {
        let Json(value) = Json::<Value>::from_request(req, state)
            .await
            .map_err(|err| Problem::new(err.status(), err.body_text()))?;
        Contract::of::<T>().parse("body", value).map(Self)
    }
}

impl<T, S> FromRequestParts<S> for Query<T>
where
    T: DeserializeOwned + JsonSchema + 'static,
    S: Send + Sync,
{
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Problem> {
        let axum::extract::Query(pairs) =
            axum::extract::Query::<Vec<(String, String)>>::try_from_uri(&parts.uri)
                .map_err(|err| Problem::new(err.status(), err.body_text()))?;
        Contract::of::<T>().parse_params("query", pairs).map(Self)
    }
}

impl<T, S> FromRequestParts<S> for Path<T>
where
    T: DeserializeOwned + JsonSchema + 'static,
    S: Send + Sync,
{
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Problem> {
        let params = RawPathParams::from_request_parts(parts, state)
            .await
            .map_err(|err| Problem::new(http::StatusCode::BAD_REQUEST, err.body_text()))?;
        let pairs = params
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        Contract::of::<T>().parse_params("path", pairs).map(Self)
    }
}

impl<T: JsonSchema + 'static> OperationInput for Body<T> {
    fn operation_input(ctx: &mut GenContext, op: &mut Operation) {
        // Compile now, so a broken schema fails at startup and not on a request
        Contract::of::<T>();
        let media = MediaType {
            schema: Some(SchemaObject {
                json_schema: ctx.schema.subschema_for::<T>(),
                example: None,
                external_docs: None,
            }),
            ..Default::default()
        };
        let body = RequestBody {
            content: [("application/json".to_string(), media)]
                .into_iter()
                .collect(),
            required: true,
            ..Default::default()
        };
        set_body(ctx, op, body);
        document_validation(ctx, op);
    }
}

impl<T: JsonSchema + 'static> OperationInput for Query<T> {
    fn operation_input(ctx: &mut GenContext, op: &mut Operation) {
        document_params::<T>(ctx, op, ParamLocation::Query);
    }
}

impl<T: JsonSchema + 'static> OperationInput for Path<T> {
    fn operation_input(ctx: &mut GenContext, op: &mut Operation) {
        document_params::<T>(ctx, op, ParamLocation::Path);
    }
}

fn document_params<T: JsonSchema + 'static>(
    ctx: &mut GenContext,
    op: &mut Operation,
    location: ParamLocation,
) {
    Contract::of::<T>();
    let params = parameters_from_schema(ctx, schema::inline::<T>(), location);
    add_parameters(ctx, op, params);
    document_validation(ctx, op);
}

fn document_validation(ctx: &mut GenContext, op: &mut Operation) {
    if let Some(problem) = Problem::operation_response(ctx, op) {
        add_response(op, 422, problem, "Validation failed");
    }
}

pub(super) fn add_response(op: &mut Operation, status: u16, mut res: Response, description: &str) {
    res.description = description.to_string();
    op.responses
        .get_or_insert_with(Default::default)
        .responses
        .insert(StatusCode::Code(status), ReferenceOr::Item(res));
}
