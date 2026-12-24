use std::fmt;

use aide::{
    generate::GenContext,
    openapi::{MediaType, Operation, Response, SchemaObject},
    operation::OperationOutput,
};
use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use schemars::JsonSchema;
use serde::Serialize;

const CONTENT_TYPE: &str = "application/problem+json";

/// Error response, as defined by RFC 9457. Return it from a handler as
/// `Result<T, Problem>`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Problem {
    /// Short name of the error, the same for every error with this status
    pub title: String,
    /// HTTP status code
    pub status: u16,
    /// What went wrong with this request
    pub detail: String,
    /// Every invalid field, when validation failed
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<FieldError>,
}

/// One invalid value in a request
#[derive(Debug, Serialize, JsonSchema)]
pub struct FieldError {
    /// Where the value is, for example `body.title`
    pub location: String,
    /// What is wrong with it. Never repeats the value itself.
    pub message: String,
}

impl Problem {
    /// The title comes from the status.
    pub fn new(status: StatusCode, detail: impl Into<String>) -> Self {
        Self {
            title: status.canonical_reason().unwrap_or("Error").to_string(),
            status: status.as_u16(),
            detail: detail.into(),
            errors: Vec::new(),
        }
    }

    /// A 422 that lists every invalid value.
    pub fn validation(errors: Vec<FieldError>) -> Self {
        Self {
            errors,
            ..Self::new(StatusCode::UNPROCESSABLE_ENTITY, "Validation failed")
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.status, self.title, self.detail)
    }
}

impl std::error::Error for Problem {}

impl IntoResponse for Problem {
    fn into_response(self) -> axum::response::Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let content_type = [(header::CONTENT_TYPE, HeaderValue::from_static(CONTENT_TYPE))];
        (status, content_type, Json(self)).into_response()
    }
}

impl OperationOutput for Problem {
    type Inner = Self;

    fn operation_response(ctx: &mut GenContext, _: &mut Operation) -> Option<Response> {
        let media = MediaType {
            schema: Some(SchemaObject {
                json_schema: ctx.schema.subschema_for::<Self>(),
                example: None,
                external_docs: None,
            }),
            ..Default::default()
        };
        Some(Response {
            description: "Error".to_string(),
            content: [(CONTENT_TYPE.to_string(), media)].into_iter().collect(),
            ..Default::default()
        })
    }

    // No status: documented as the default response, for any error
    fn inferred_responses(
        ctx: &mut GenContext,
        op: &mut Operation,
    ) -> Vec<(Option<u16>, Response)> {
        Self::operation_response(ctx, op)
            .map(|res| (None, res))
            .into_iter()
            .collect()
    }
}
