# pakta

Typed [Axum](https://github.com/tokio-rs/axum) handlers, with OpenAPI 3.1 docs and request validation from the same types. In the style of [Huma](https://github.com/danielgtaylor/huma) for Go.

*Pakta* is Indonesian for "pact": your types are the agreement between the server and its clients.

> **Early days.** Not on crates.io yet, and the API will change. See the [roadmap](https://github.com/adiatma85/pakta/blob/main/ROADMAP.md).

## What you get

- **One source of truth.** A rule on a field ends up in the docs and is checked before your handler runs.
- **Useful errors.** Every invalid field is listed with its location, as `application/problem+json` ([RFC 9457](https://www.rfc-editor.org/rfc/rfc9457)).
- **No leaked input.** Validation errors never repeat the rejected value, so a bad password doesn't end up in a response.
- **Plain Axum.** You get a normal `axum::Router` back. There are no route macros.

## Example

```rust
use axum::Json;
use pakta::{
    Api, Body, Created,
    aide::axum::{ApiRouter, routing::post_with},
    docs,
    schemars::{self, JsonSchema},
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
struct Todo {
    /// Shown on the board
    #[schemars(length(min = 1, max = 80))]
    title: String,
}

async fn create(Body(todo): Body<Todo>) -> Created<Todo> {
    Created(todo)
}

let (router, openapi) = Api::new("Todo API", "1.0.0").build(|| {
    ApiRouter::new().api_route(
        "/todos",
        post_with(create, docs("create-todo", "Todos", "Create a todo")),
    )
});

// `openapi` is the document. Serve it, or write it to a file.
let app: axum::Router = router.route(
    "/openapi.json",
    axum::routing::get(|| async move { Json(openapi) }),
);
```

An empty title never reaches `create`:

```json
{
  "title": "Unprocessable Entity",
  "status": 422,
  "detail": "Validation failed",
  "errors": [
    { "location": "body.title", "message": "value is shorter than 1 character" }
  ]
}
```

[`examples/todo.rs`](https://github.com/adiatma85/pakta/blob/main/examples/todo.rs) is a complete API. Run it with `cargo run --example todo`.

## Install

```toml
[dependencies]
pakta = { git = "https://github.com/adiatma85/pakta" }
axum = "0.8"
serde = { version = "1", features = ["derive"] }
```

Use the `schemars` that pakta re-exports, as in the example. A `schemars` 1.x derive does not work with it.

The `swagger`, `scalar` and `redoc` features turn on [aide](https://github.com/tamasfe/aide)'s docs pages.

## Good to know

- Use `Body`, `Query` and `Path` from pakta. Axum's own extractors skip the validation.
- `Path<T>` takes a struct with one field for each parameter in the route.
- Create the routes inside the closure you pass to `build`, or their schemas go missing.
- `document_auth` only writes the docs. You still add the middleware that checks the credentials.

## Generate a client

The document is standard OpenAPI, so any generator can read it. For TypeScript, with [Orval](https://orval.dev):

```sh
cargo run --example todo -- --openapi > openapi.json
npx orval --input openapi.json --output client.ts --client fetch
```

## Built on

[aide](https://github.com/tamasfe/aide) writes the document, [schemars](https://github.com/GREsau/schemars) turns types into schemas, and [jsonschema](https://github.com/Stranger6667/jsonschema) checks requests against them.

## License

[MIT](https://github.com/adiatma85/pakta/blob/main/LICENSE)
