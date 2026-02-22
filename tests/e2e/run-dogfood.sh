#!/usr/bin/env bash
set -euo pipefail

# ---------------------------------------------------------------------------
# SoftTrack Dogfood E2E — Orchestrator
#
# Runs the Playwright E2E test, then reports screenshots and metrics
# back to SoftTrack via the CLI.
#
# Prerequisites:
#   - Server running at $SOFTTRACK_SERVER (default: http://localhost:3000)
#   - Frontend served at http://localhost:8081 (via trunk serve)
#   - SOFTTRACK_API_KEY exported (project-scoped API key with write perms)
# ---------------------------------------------------------------------------

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

PROJECT="${SOFTTRACK_PROJECT:-softtrack-dashboard}"
PIPELINE="${SOFTTRACK_PIPELINE:-e2e-dogfood}"
SERVER="${SOFTTRACK_SERVER:-http://localhost:3000}"
CLI="${SOFTTRACK_CLI:-cargo run -p softtrack-cli --}"

OUTPUT_DIR="$SCRIPT_DIR/output"

# ---------------------------------------------------------------------------
# 1. Ensure project + pipeline exist (idempotent — ignore "already exists")
# ---------------------------------------------------------------------------
echo "==> Ensuring project '$PROJECT' and pipeline '$PIPELINE' exist..."
$CLI --server "$SERVER" project create \
  --slug "$PROJECT" \
  --name "SoftTrack Dashboard" \
  --description "Dogfood project tracking dashboard E2E health" 2>/dev/null || true

$CLI --server "$SERVER" pipeline create \
  --project "$PROJECT" \
  --slug "$PIPELINE" \
  --name "E2E Dogfood" \
  --description "Playwright end-to-end test of the full UI" 2>/dev/null || true

# ---------------------------------------------------------------------------
# 2. Run Playwright test
# ---------------------------------------------------------------------------
echo "==> Running Playwright E2E test..."
PLAYWRIGHT_EXIT=0
(cd "$SCRIPT_DIR" && npx playwright test dogfood.spec.ts) || PLAYWRIGHT_EXIT=$?

if [ ! -f "$OUTPUT_DIR/metrics.json" ]; then
  echo "ERROR: metrics.json not found — Playwright test likely failed before writing output."
  exit 1
fi

# ---------------------------------------------------------------------------
# 3. Start a SoftTrack run
# ---------------------------------------------------------------------------
COMMIT=$(git -C "$REPO_ROOT" rev-parse HEAD)
BRANCH=$(git -C "$REPO_ROOT" rev-parse --abbrev-ref HEAD)

echo "==> Starting run (commit=$COMMIT branch=$BRANCH)..."
RUN_JSON=$($CLI --server "$SERVER" run start \
  --project "$PROJECT" \
  --pipeline "$PIPELINE" \
  --commit "$COMMIT" \
  --branch "$BRANCH")

RUN_ID=$(echo "$RUN_JSON" | jq -r '.id')
echo "    Run ID: $RUN_ID"

# ---------------------------------------------------------------------------
# 4. Upload screenshots
# ---------------------------------------------------------------------------
echo "==> Uploading screenshots..."
SCREENSHOT_COUNT=0
for screenshot in "$OUTPUT_DIR"/screenshots/*.png; do
  [ -f "$screenshot" ] || continue
  name=$(basename "$screenshot" .png)
  $CLI --server "$SERVER" screenshot upload \
    --run "$RUN_ID" \
    --name "$name" \
    --workflow "e2e-dogfood" \
    --file "$screenshot" > /dev/null
  SCREENSHOT_COUNT=$((SCREENSHOT_COUNT + 1))
  echo "    Uploaded: $name"
done
echo "    Total: $SCREENSHOT_COUNT screenshots"

# ---------------------------------------------------------------------------
# 5. Push metrics
# ---------------------------------------------------------------------------
echo "==> Pushing metrics..."
METRIC_COUNT=0
jq -c '.[]' "$OUTPUT_DIR/metrics.json" | while IFS= read -r metric; do
  name=$(echo "$metric" | jq -r '.name')
  mtype=$(echo "$metric" | jq -r '.metric_type')
  value=$(echo "$metric" | jq -r '.value')
  unit=$(echo "$metric" | jq -r '.unit')
  context=$(echo "$metric" | jq -r '.context // empty')

  ARGS=(--run "$RUN_ID" --name "$name" --type "$mtype" --value "$value" --unit "$unit")
  [ -n "$context" ] && ARGS+=(--context "$context")

  $CLI --server "$SERVER" metric push "${ARGS[@]}" > /dev/null
  echo "    Pushed: $name = $value $unit"
done

# ---------------------------------------------------------------------------
# 6. Finish the run
# ---------------------------------------------------------------------------
if [ "$PLAYWRIGHT_EXIT" -eq 0 ]; then
  STATUS="completed"
else
  STATUS="failed"
fi

echo "==> Finishing run with status=$STATUS..."
$CLI --server "$SERVER" run finish \
  --project "$PROJECT" \
  --pipeline "$PIPELINE" \
  --run "$RUN_ID" \
  --status "$STATUS" > /dev/null

# ---------------------------------------------------------------------------
# Done
# ---------------------------------------------------------------------------
echo ""
echo "Run $RUN_ID reported to $SERVER (status: $STATUS)"
echo "View at: http://localhost:8081/#/$PROJECT/pipelines/$PIPELINE"
