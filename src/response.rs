use aide::{
    generate::GenContext,
    openapi::{Operation, Response},
    operation::OperationOutput,
};
use axum::{Json, http::StatusCode, response::IntoResponse};
use schemars::JsonSchema;
use serde::Serialize;

/// JSON response with status 201. Use [`axum::Json`] for a 200.
pub struct Created<T>(pub T);

impl<T: Serialize> IntoResponse for Created<T> {
    fn into_response(self) -> axum::response::Response {
        (StatusCode::CREATED, Json(self.0)).into_response()
    }
}

impl<T: JsonSchema> OperationOutput for Created<T> {
    type Inner = T;

    fn operation_response(ctx: &mut GenContext, op: &mut Operation) -> Option<Response> {
        let mut res = Json::<T>::operation_response(ctx, op)?;
        res.description = "Created".to_string();
        Some(res)
    }

    fn inferred_responses(
        ctx: &mut GenContext,
        op: &mut Operation,
    ) -> Vec<(Option<u16>, Response)> {
        Self::operation_response(ctx, op)
            .map(|res| (Some(201), res))
            .into_iter()
            .collect()
    }
}
