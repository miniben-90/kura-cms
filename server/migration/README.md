# Migrations

```sh
# from server/
cargo run -p migration -- status
cargo run -p migration -- generate create_users   # creates a migration file
cargo run -p migration -- up
cargo run -p migration -- down
```

The command reads `DATABASE_URL` (see `server/.env.example`).
