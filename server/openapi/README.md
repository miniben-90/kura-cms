# OpenAPI contract generator (development)

Writes the API specification (`api::routes::openapi()`); not included in the Docker image.
Paths are relative to the folder `cargo` is run from (here `server/`).

```sh
# from server/
cargo run -p openapi -- --output ../docs/openapi.json   # the versioned JSON contract
cargo run -p openapi --                                 # JSON on standard output
cargo run -p openapi -- --format yaml                   # YAML on standard output
cargo run -p openapi -- --format yaml -o ../docs/openapi.yaml   # the versioned YAML contract (input of `yarn gen:api`)
```

Under PowerShell, always use `--output` rather than a `>` redirect (which would write UTF-16).
Simplest: `UPDATE_OPENAPI=1 cargo test -p api --test integration committed_openapi` writes both files (then
`cd ../backoffice && yarn gen:api`); the same test, without the variable, fails in CI if either is stale.
