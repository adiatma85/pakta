use axum::{
    Json, Router,
    body::to_bytes,
    http::{Request, StatusCode, header},
    middleware::{self, Next},
    response::IntoResponse,
};
use pakta::{
    Api, Body, Created, Path, Problem, Query,
    aide::axum::{
        ApiRouter,
        routing::{get_with, post_with},
    },
    bearer, docs, document_auth,
    schemars::{self, JsonSchema},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Serialize, Deserialize, JsonSchema)]
struct Account {
    #[schemars(length(min = 1, max = 5))]
    name: String,
    #[schemars(email)]
    email: String,
    #[schemars(length(min = 8))]
    password: String,
    nested: Option<Nested>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
struct Nested {
    small: i32,
}

#[derive(Serialize, Deserialize, JsonSchema)]
struct Id {
    id: i32,
}

#[derive(Serialize, Deserialize, JsonSchema)]
struct Filter {
    ids: Option<Vec<i32>>,
    #[schemars(range(min = 1, max = 100))]
    limit: Option<u64>,
    #[serde(default)]
    all: bool,
    #[serde(flatten)]
    page: Page,
}

#[derive(Serialize, Deserialize, JsonSchema)]
struct Page {
    page: Option<u64>,
}

async fn create(Body(account): Body<Account>) -> Result<Created<Account>, Problem> {
    Ok(Created(account))
}

async fn list(Query(filter): Query<Filter>) -> Json<Filter> {
    Json(filter)
}

async fn read(Path(id): Path<Id>) -> Json<Id> {
    Json(id)
}

async fn deny(_: axum::extract::Request, _: Next) -> impl IntoResponse {
    Problem::new(StatusCode::UNAUTHORIZED, "No token")
}

fn app() -> (Router, Value) {
    let (router, api) = Api::new("Test", "1.2.3")
        .security_scheme("token", bearer("JWT"))
        .build(|| {
            let private = ApiRouter::new().api_route(
                "/private/{id}",
                get_with(read, docs("read-private", "Test", "Read")),
            );
            ApiRouter::new()
                .api_route(
                    "/accounts",
                    post_with(create, docs("create", "Test", "Create"))
                        .get_with(list, docs("list", "Test", "List")),
                )
                .api_route(
                    "/accounts/{id}",
                    get_with(read, docs("read", "Test", "Read")),
                )
                .merge(document_auth(private, "token").route_layer(middleware::from_fn(deny)))
        });
    (router, serde_json::to_value(api).unwrap())
}

async fn send(method: &str, path: &str, body: Option<&str>) -> (u16, String, Value) {
    let mut req = Request::builder().method(method).uri(path);
    if body.is_some() {
        req = req.header(header::CONTENT_TYPE, "application/json");
    }
    let body = axum::body::Body::from(body.unwrap_or_default().to_string());
    let res = app().0.oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status().as_u16();
    let content_type = res.headers()[header::CONTENT_TYPE].to_str().unwrap().into();
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (status, content_type, serde_json::from_slice(&body).unwrap())
}

#[tokio::test]
async fn valid_requests_reach_the_handler_with_typed_values() {
    let account =
        json!({ "name": "A", "email": "a@example.com", "password": "password-1", "nested": null });
    let (status, _, body) = send("POST", "/accounts", Some(&account.to_string())).await;
    assert_eq!((status, body), (201, account));

    let (status, _, body) =
        send("GET", "/accounts?ids=1&ids=2&limit=5&all=true&page=3", None).await;
    assert_eq!(status, 200);
    assert_eq!(
        body,
        json!({ "ids": [1, 2], "limit": 5, "all": true, "page": 3 })
    );
}

#[tokio::test]
async fn invalid_requests_say_where_the_problem_is() {
    let account = |field: &str, value: Value| {
        let mut body = json!({ "name": "A", "email": "a@example.com", "password": "password-1" });
        body[field] = value;
        Some(body.to_string())
    };
    let cases = [
        ("POST", "/accounts", Some("{}".to_string()), "body"),
        ("POST", "/accounts", account("name", json!("")), "body.name"),
        (
            "POST",
            "/accounts",
            account("nested", json!({ "small": 99_999_999_999_u64 })),
            "body.nested.small",
        ),
        ("GET", "/accounts?limit=0", None, "query.limit"),
        ("GET", "/accounts?limit=1&limit=2", None, "query.limit"),
        ("GET", "/accounts?ids=1&ids=x", None, "query.ids.1"),
        ("GET", "/accounts?page=x", None, "query.page"),
        ("GET", "/accounts/abc", None, "path.id"),
        ("GET", "/accounts/99999999999", None, "path.id"),
    ];
    for (method, path, body, location) in cases {
        let (status, content_type, res) = send(method, path, body.as_deref()).await;
        assert_eq!(status, 422, "{method} {path}: {res}");
        assert_eq!(content_type, "application/problem+json");
        assert_eq!(res["errors"][0]["location"], location, "{res}");
    }
}

#[tokio::test]
async fn every_invalid_field_is_reported_without_its_value() {
    let body = r#"{"name":"too long","email":"nope","password":"hunter2"}"#;
    let (_, _, res) = send("POST", "/accounts", Some(body)).await;
    assert_eq!(res["errors"].as_array().unwrap().len(), 3, "{res}");
    assert!(!res.to_string().contains("hunter2"), "{res}");
}

#[tokio::test]
async fn unreadable_bodies_are_problems_too() {
    let (status, content_type, _) = send("POST", "/accounts", Some("{")).await;
    assert_eq!(
        (status, content_type.as_str()),
        (400, "application/problem+json")
    );
    let (status, content_type, _) = send("POST", "/accounts", None).await;
    assert_eq!(
        (status, content_type.as_str()),
        (415, "application/problem+json")
    );
}

#[test]
fn the_document_comes_from_the_types() {
    let (_, doc) = app();
    assert_eq!(doc["openapi"], "3.1.0");
    assert_eq!(doc["info"]["version"], "1.2.3");
    let schema = &doc["components"]["schemas"]["Account"]["properties"];
    assert_eq!(schema["name"]["maxLength"], 5);

    let create = &doc["paths"]["/accounts"]["post"];
    assert_eq!(create["operationId"], "create");
    assert!(create["responses"]["201"]["content"]["application/json"].is_object());
    assert!(create["responses"]["422"]["content"]["application/problem+json"].is_object());

    let names: Vec<_> = doc["paths"]["/accounts"]["get"]["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|param| param["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["all", "ids", "limit", "page"]);
}

#[tokio::test]
async fn only_secured_routes_document_their_scheme() {
    let (_, doc) = app();
    let scheme = &doc["components"]["securitySchemes"]["token"];
    assert_eq!(scheme["scheme"], "bearer");

    let private = &doc["paths"]["/private/{id}"]["get"];
    assert_eq!(private["security"], json!([{ "token": [] }]));
    assert!(private["responses"]["401"].is_object());
    assert!(doc["paths"]["/accounts"]["get"].get("security").is_none());

    assert_eq!(send("GET", "/private/1", None).await.0, 401);
}

#[test]
#[should_panic(expected = "duplicate operation id \"same\"")]
fn operation_ids_must_be_unique() {
    let _ = Api::new("Test", "1").build::<()>(|| {
        ApiRouter::new()
            .api_route("/a", get_with(read, docs("same", "T", "A")))
            .api_route("/b", get_with(read, docs("same", "T", "B")))
    });
}

#[test]
#[should_panic(expected = "undeclared security scheme \"token\"")]
fn security_schemes_must_be_declared() {
    let _ = Api::new("Test", "1").build::<()>(|| {
        document_auth(
            ApiRouter::new().api_route("/a", get_with(read, docs("a", "T", "A"))),
            "token",
        )
    });
}
