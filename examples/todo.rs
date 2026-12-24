//! `cargo run --example todo` serves the API on port 3000.
//! `cargo run --example todo -- --openapi` prints its OpenAPI document.

use std::sync::{Arc, Mutex};

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use pakta::{
    Api, Body, Created, Path, Problem, Query,
    aide::{
        axum::{
            ApiRouter,
            routing::{get_with, post_with},
        },
        openapi::OpenApi,
    },
    docs,
    schemars::{self, JsonSchema},
};
use serde::{Deserialize, Serialize};

type Todos = Arc<Mutex<Vec<Todo>>>;

#[derive(Clone, Serialize, JsonSchema)]
struct Todo {
    id: u32,
    title: String,
    status: Status,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
enum Status {
    Todo,
    InProgress,
    Done,
}

#[derive(Deserialize, JsonSchema)]
struct CreateTodo {
    /// Shown on the board
    #[schemars(length(min = 1, max = 80))]
    title: String,
}

#[derive(Deserialize, JsonSchema)]
struct TodoPath {
    id: u32,
}

#[derive(Deserialize, JsonSchema)]
struct ListTodos {
    /// Only todos with this status
    status: Option<Status>,
}

async fn create(State(todos): State<Todos>, Body(new): Body<CreateTodo>) -> Created<Todo> {
    let mut todos = todos.lock().unwrap();
    let todo = Todo {
        id: todos.len() as u32 + 1,
        title: new.title,
        status: Status::Todo,
    };
    todos.push(todo.clone());
    Created(todo)
}

async fn list(State(todos): State<Todos>, Query(query): Query<ListTodos>) -> Json<Vec<Todo>> {
    let mut todos = todos.lock().unwrap().clone();
    todos.retain(|todo| query.status.is_none_or(|status| status == todo.status));
    Json(todos)
}

async fn read(
    State(todos): State<Todos>,
    Path(path): Path<TodoPath>,
) -> Result<Json<Todo>, Problem> {
    let todos = todos.lock().unwrap();
    let todo = todos.iter().find(|todo| todo.id == path.id);
    todo.cloned()
        .map(Json)
        .ok_or_else(|| Problem::new(StatusCode::NOT_FOUND, "No such todo"))
}

pub fn app() -> (Router, OpenApi) {
    let (router, api) = Api::new("Todo API", "1.0.0").build(|| {
        ApiRouter::new()
            .api_route(
                "/todos",
                post_with(create, docs("create-todo", "Todos", "Create a todo"))
                    .get_with(list, docs("list-todos", "Todos", "List todos")),
            )
            .api_route(
                "/todos/{id}",
                get_with(read, docs("get-todo", "Todos", "Get a todo")),
            )
    });
    let spec = api.clone();
    let router = router
        .route("/openapi.json", get(|| async move { Json(spec) }))
        .with_state(Todos::default());
    (router, api)
}

#[tokio::main]
async fn main() {
    let (router, api) = app();
    if std::env::args().any(|arg| arg == "--openapi") {
        println!("{}", serde_json::to_string_pretty(&api).unwrap());
        return;
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .unwrap();
    println!("http://127.0.0.1:3000/openapi.json");
    axum::serve(listener, router).await.unwrap();
}
