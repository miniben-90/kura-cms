# OpenAPI contract generator (development)

Writes the API specification (`api::routes::openapi()`); not included in the Docker image.
Paths are relative to the folder `cargo` is run from (here `server/`).

```sh
# from server/
cargo run -p openapi -- --output ../docs/openapi.json   # updates the versioned contract (then: cd ../backoffice && yarn gen:api)
cargo run -p openapi --                                 # JSON on standard output
cargo run -p openapi -- --format yaml                   # YAML on standard output
cargo run -p openapi -- --format yaml -o openapi.yaml   # YAML file
```

Under PowerShell, always use `--output` rather than a `>` redirect (which would write UTF-16).
Equivalent alternative: `UPDATE_OPENAPI=1 cargo test -p api --test integration committed_openapi`.
