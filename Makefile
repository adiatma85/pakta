.PHONY: test
test:
	cargo test --all-features

.PHONY: lint
lint:
	cargo clippy --all-targets --all-features -- -D warnings

.PHONY: format
format:
	cargo +nightly fmt

.PHONY: format-check
format-check:
	cargo +nightly fmt -- --check

# Updates the committed OpenAPI document of the example
.PHONY: openapi
openapi:
	cargo run --quiet --example todo -- --openapi > examples/todo.openapi.json.tmp
	mv examples/todo.openapi.json.tmp examples/todo.openapi.json
