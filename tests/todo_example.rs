//! Runs the example, so the code people copy keeps working.

#[allow(dead_code)]
#[path = "../examples/todo.rs"]
mod todo;

use axum::{body::Body, http::Request};
use tower::ServiceExt;

/// `make openapi` updates the file
#[test]
fn committed_spec_is_up_to_date() {
    let spec = serde_json::to_string_pretty(&todo::app().1).unwrap();
    assert_eq!(
        spec.trim(),
        include_str!("../examples/todo.openapi.json").trim(),
        "run `make openapi`"
    );
}

#[tokio::test]
async fn a_created_todo_can_be_read() {
    let (app, _) = todo::app();
    let create = Request::post("/todos")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"title":"Write docs"}"#))
        .unwrap();
    assert_eq!(app.clone().oneshot(create).await.unwrap().status(), 201);

    for (path, want) in [
        ("/todos/1", 200),
        ("/todos/2", 404),
        ("/todos?status=nope", 422),
    ] {
        let req = Request::get(path).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), want, "{path}");
    }
}
