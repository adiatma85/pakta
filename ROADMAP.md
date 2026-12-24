# Roadmap

## Checkpoint

Where the project is now. Updated 2026-12-24.

**Works, with tests:**

- [x] `Body`, `Query` and `Path` are validated against the schema of their type
- [x] Every invalid field is reported, without repeating its value
- [x] Errors are `application/problem+json`
- [x] OpenAPI 3.1 document from the handler types
- [x] Any security scheme, not only bearer tokens
- [x] Startup fails on a duplicate operation id or an undeclared security scheme
- [x] Example API with a committed document, and a test that fails when it is stale

**Known limits:**

- Axum only
- JSON bodies only
- Header and cookie inputs are not validated or documented
- Response headers are not documented
- `schemars` 0.9 only, because the stable `aide` needs it. Support for 1.x is in an `aide` alpha.

## Target

### 0.1: first release on crates.io

The goal: someone with an Axum API can adopt this one route at a time, and trust the document.

- [ ] `Header` and `Cookie` inputs
- [ ] Typed response headers
- [ ] A helper for the "is the committed document stale?" test, so apps don't write their own
- [ ] A TypeScript client generated from the example in CI, and type-checked
- [ ] Used by [rust-api-boilerplate](https://github.com/adiatma85/rust-api-boilerplate)
- [ ] Decide between `schemars` 0.9 and waiting for the next stable `aide`

### Later

- [ ] Form and multipart bodies
- [ ] Conditional requests (`If-Match`, `If-None-Match`)
- [ ] Generated `PATCH` operations, as in Huma
- [ ] Guide for clients in other languages

### Not planned

- **Other frameworks**, until someone needs one. The validation code is kept apart from Axum so that it stays possible.
- **Our own client generator.** The document is standard OpenAPI, and good generators exist.
- **Database, auth or config features.** This is a layer on Axum, not a framework.
