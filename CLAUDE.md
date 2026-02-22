# SoftTrack

Self-hosted server for tracking CI/CD soft results (metrics, screenshots, visual diffs, LLM analyses). Rust workspace with 7 crates.

## Workspace Structure

| Crate | Purpose |
|-------|---------|
| `softtrack-core` | Domain models, repository traits, blob storage trait, in-memory test utils |
| `softtrack-server` | Axum HTTP server, REST/file services (RAS macros), auth system |
| `softtrack-db` | PostgreSQL repositories (SQLx runtime queries), migrations |
| `softtrack-storage` | Blob storage backends (local filesystem, S3) |
| `softtrack-diff` | Pixel-level image diffing |
| `softtrack-client` | Rust HTTP client library |
| `softtrack-cli` | CLI binary (wraps client) |

## Key Patterns

- **Repository pattern**: async traits in `softtrack-core/src/repositories/`, implementations in `softtrack-db/src/repos/`
- **In-memory repos**: `softtrack-core/src/test_utils.rs` (behind `test-utils` feature) -- used by all integration tests
- **RAS macros**: `rest_service!{}` for REST endpoints, `file_service!{}` for multipart uploads (screenshots)
  - REST method names: `{http_method}_{path}` with `by_{param}` for path params (e.g. `get_projects_by_slug`)
  - File service method names: `{path_segments}` without `by_` prefix (e.g. `runs_screenshots`)
  - REST endpoints return `RestResult<T>` using `RestResponse::ok()`, `RestResponse::created()`, `RestResponse::no_content()`
  - File endpoints return `Result<impl IntoResponse, {Service}FileError>`
  - All builders require `.auth_provider(...)` call before `.build()`
- **Newtype IDs**: `ProjectId(Uuid)`, `RunId(Uuid)`, `AnalysisId(Uuid)`, etc. -- all in `softtrack-core/src/models/`
- **SQLx runtime queries**: uses `sqlx::query()` with `.bind()` (not compile-time `query_as!` macros)
- **Auth**: `NoopAuthProvider` for unauthenticated endpoints, `SoftTrackAuthProvider` for JWT + API key auth
- **API keys**: prefixed with `stk_`, Argon2 hashed, prefix-based lookup
- **Permissions**: defined in `ProjectRole::permissions()` in `softtrack-core/src/models/user.rs` -- must add new `{entity}:read`/`{entity}:write` entries when adding new entities

## Building & Testing

```bash
cargo check --workspace       # type-check everything
cargo test --workspace        # run all tests (no database needed)
cargo run -p softtrack-server # run the server (needs PostgreSQL + env vars)
```

Integration tests live in `crates/softtrack-server/tests/` and use `axum-test` with in-memory repos.

## Configuration

All env vars use `SOFTTRACK_` prefix (parsed via `envy`). See `crates/softtrack-server/src/config.rs`.

Required: `DATABASE_URL`, `JWT_SECRET`. Optional: `HOST`, `PORT`, `STORAGE_PATH`, `OAUTH_GITHUB_CLIENT_ID`, `OAUTH_GITHUB_CLIENT_SECRET`, `OAUTH_REDIRECT_BASE_URL`.

## Dependencies

- RAS (Rust Agent Stack) macros from `https://github.com/JedimEmO/rust-agent-stack` (git dependency)
- Server feature flags: `server` and `client` (both enabled by default) -- RAS macros gate generated code behind these

<!-- refstore -->
## refstore

This project uses refstore to manage reference documentation. Synced references live in `.references/` -- **read them directly with your filesystem tools** (Read, Grep, Glob). Each subdirectory maps to an entry in `refstore.toml`.

Do NOT use MCP tools to read reference content. MCP tools are for discovery and management only.

Commands: `refstore status`, `refstore sync`, `refstore list`, `refstore search <query>`, `refstore add <name>`, `refstore add --bundle <name>`, `refstore remove <name> --purge`

MCP tools: `list_references`, `get_reference`, `add_to_project`, `list_bundles`, `get_bundle`, `get_tutorial`
