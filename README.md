# SoftTrack

A self-hosted server for tracking "soft results" from CI/CD pipelines -- performance metrics, UX measurements, screenshots, LLM-generated UI analyses, and other data that doesn't produce hard pass/fail outcomes.

SoftTrack gives teams visibility into how these metrics evolve across commits and branches, with visual diff capabilities for UI screenshots and trend tracking for qualitative analyses.

## Features

- **Structured metrics** -- typed measurements (duration, percentage, score, size, numeric) with units
- **Screenshot tracking** -- upload, store, and compare UI screenshots across runs
- **LLM analyses** -- store AI-generated UI feedback as named text entries, with optional source model tracking and cross-run comparison
- **Visual diff** -- pixel-level image comparison with change detection and diff overlays
- **Multi-project** -- organize work into projects with pipelines and runs
- **Git-aware** -- runs are linked to commit SHAs and branches
- **Pluggable storage** -- local filesystem (default) or S3-compatible blob storage
- **Auth** -- OAuth2 (GitHub) for humans, API keys (`stk_...`) for CI pipelines
- **CLI tool** -- push metrics and screenshots from CI scripts
- **Rust client library** -- integrate directly from Rust code

## Architecture

```
softtrack/
├── crates/
│   ├── softtrack-core/       # Domain models, repository traits, blob storage trait
│   ├── softtrack-server/     # Axum HTTP server, REST services, auth
│   ├── softtrack-db/         # PostgreSQL repositories (SQLx), migrations
│   ├── softtrack-storage/    # Local filesystem + S3 blob storage
│   ├── softtrack-diff/       # Pixel-level image diffing
│   ├── softtrack-client/     # Rust HTTP client library
│   └── softtrack-cli/        # CLI binary
```

## Quick Start

### Prerequisites

- Rust 1.75+
- PostgreSQL 15+

### Run the server

```bash
export SOFTTRACK_DATABASE_URL=postgres://user:pass@localhost/softtrack
export SOFTTRACK_JWT_SECRET=your-secret-key
export SOFTTRACK_STORAGE_PATH=./data/storage

cargo run -p softtrack-server
```

Migrations run automatically on startup.

### Optional: GitHub OAuth2

```bash
export SOFTTRACK_OAUTH_GITHUB_CLIENT_ID=...
export SOFTTRACK_OAUTH_GITHUB_CLIENT_SECRET=...
export SOFTTRACK_OAUTH_REDIRECT_BASE_URL=http://localhost:3000
```

### CLI usage

```bash
export SOFTTRACK_SERVER=http://localhost:3000
export SOFTTRACK_API_KEY=stk_...

# Start a run
RUN_ID=$(softtrack run start \
  --project my-app \
  --pipeline ci \
  --commit $GIT_SHA \
  --branch $GIT_BRANCH | jq -r '.id')

# Push metrics
softtrack metric push \
  --run $RUN_ID \
  --name page_load_time \
  --type duration \
  --value 1250 \
  --unit milliseconds

# Upload a screenshot
softtrack screenshot upload \
  --run $RUN_ID \
  --name checkout-step-3 \
  --workflow checkout \
  --file ./screenshot.png

# Submit an LLM analysis
softtrack analysis submit \
  --run $RUN_ID \
  --name homepage-accessibility \
  --body "All elements have appropriate ARIA labels." \
  --source-model claude-sonnet-4

# Upload screenshot + analysis in one command
softtrack analysis submit-for-screenshot \
  --run $RUN_ID \
  --screenshot-name checkout-step-3 \
  --file ./screenshot.png \
  --name checkout-a11y \
  --body "Missing alt text on 2 images." \
  --source-model claude-sonnet-4

# Finish the run
softtrack run finish \
  --project my-app \
  --pipeline ci \
  --run $RUN_ID \
  --status completed
```

## Configuration

All configuration is via environment variables with a `SOFTTRACK_` prefix:

| Variable | Required | Default | Description |
|----------|----------|---------|-------------|
| `SOFTTRACK_DATABASE_URL` | Yes | -- | PostgreSQL connection string |
| `SOFTTRACK_JWT_SECRET` | Yes | -- | Secret for signing JWT tokens |
| `SOFTTRACK_HOST` | No | `0.0.0.0` | Server bind address |
| `SOFTTRACK_PORT` | No | `3000` | Server port |
| `SOFTTRACK_STORAGE_PATH` | No | `./data/storage` | Local blob storage directory |
| `SOFTTRACK_OAUTH_GITHUB_CLIENT_ID` | No | -- | GitHub OAuth2 client ID |
| `SOFTTRACK_OAUTH_GITHUB_CLIENT_SECRET` | No | -- | GitHub OAuth2 client secret |
| `SOFTTRACK_OAUTH_REDIRECT_BASE_URL` | No | `http://{host}:{port}` | Base URL for OAuth2 callbacks |

## API Overview

### Projects & Pipelines

```
POST   /api/projects                                    Create project
GET    /api/projects                                    List projects
GET    /api/projects/{slug}                             Get project
PUT    /api/projects/{slug}                             Update project
DELETE /api/projects/{slug}                             Delete project

POST   /api/projects/{slug}/pipelines                   Create pipeline
GET    /api/projects/{slug}/pipelines                   List pipelines
GET    /api/projects/{slug}/pipelines/{pipeline_slug}   Get pipeline
```

### Runs

```
POST   /api/projects/{slug}/pipelines/{pipeline}/runs           Start run
GET    /api/projects/{slug}/pipelines/{pipeline}/runs           List runs
GET    /api/projects/{slug}/pipelines/{pipeline}/runs/{id}      Get run
PATCH  /api/projects/{slug}/pipelines/{pipeline}/runs/{id}      Update run status
```

### Metrics

```
POST   /api/runs/{run_id}/metrics                       Submit metrics batch
GET    /api/runs/{run_id}/metrics                       Get run metrics
GET    /api/pipelines/{id}/metrics/history              Metric history
GET    /api/compare/runs/{run_a}/{run_b}/metrics       Compare metrics between runs
```

### Screenshots

```
POST   /api/runs/{run_id}/screenshots                   Upload screenshot (multipart)
GET    /api/runs/{run_id}/screenshots/list              List screenshots
GET    /api/screenshots/{id}/image                      Download image
```

### Analyses

```
POST   /api/runs/{run_id}/analyses                      Submit analyses batch (JSON)
GET    /api/runs/{run_id}/analyses                      List analyses for a run
GET    /api/pipelines/{id}/analyses/history             Analysis history by name
GET    /api/compare/runs/{run_a}/{run_b}/analyses       Compare analyses between runs
```

### Auth

```
POST   /api/auth/oauth/begin                            Start OAuth2 flow
POST   /api/auth/oauth/callback                         Complete OAuth2
POST   /api/auth/refresh                                Refresh JWT token
POST   /api/projects/{id}/api_keys                      Create API key
GET    /api/projects/{id}/api_keys                      List API keys
DELETE /api/projects/{id}/api_keys/{key_id}             Revoke API key
```

## Testing

Tests use in-memory repository implementations -- no database required:

```bash
cargo test --workspace
```

## License

MIT
