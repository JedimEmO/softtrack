import { test, expect, type Page, type CDPSession } from "@playwright/test";
import * as fs from "fs";
import * as path from "path";

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

interface Metric {
  name: string;
  metric_type: string;
  value: number;
  unit: string;
  context?: string;
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const OUTPUT_DIR = path.resolve(__dirname, "output");
const SCREENSHOTS_DIR = path.join(OUTPUT_DIR, "screenshots");

function ensureDirs() {
  fs.mkdirSync(SCREENSHOTS_DIR, { recursive: true });
}

/** Collect heap usage via CDP Performance.getMetrics */
async function getHeapMB(cdp: CDPSession): Promise<number> {
  const { metrics } = await cdp.send("Performance.getMetrics");
  const heap = metrics.find((m: any) => m.name === "JSHeapUsedSize");
  return heap ? heap.value / (1024 * 1024) : 0;
}

/** Count DOM nodes on the page */
async function getDomNodeCount(page: Page): Promise<number> {
  return page.evaluate(() => document.querySelectorAll("*").length);
}

/** Take a named screenshot and return heap + DOM metrics */
async function capture(
  page: Page,
  cdp: CDPSession,
  stepName: string,
  collectMetrics: boolean = true
): Promise<{ heapMB: number; domNodes: number }> {
  await page.screenshot({
    path: path.join(SCREENSHOTS_DIR, `${stepName}.png`),
    fullPage: true,
  });

  if (!collectMetrics) return { heapMB: 0, domNodes: 0 };

  const heapMB = await getHeapMB(cdp);
  const domNodes = await getDomNodeCount(page);
  return { heapMB, domNodes };
}

/** Wait for network to settle after a hash navigation */
async function waitForStable(page: Page) {
  // Give the WASM app time to react to the hash change and fire requests
  await page.waitForLoadState("networkidle");
  // Extra settle time for Yew/WASM rendering
  await page.waitForTimeout(500);
}

/** Navigate to a hash route and wait for stability */
async function hashNavigate(page: Page, hashPath: string) {
  await page.evaluate((h: string) => {
    window.location.hash = h;
  }, hashPath);
  await waitForStable(page);
}

// ---------------------------------------------------------------------------
// Test
// ---------------------------------------------------------------------------

test.describe("SoftTrack Dashboard — Dogfood E2E", () => {
  test("full user journey with screenshots and metrics", async ({
    page,
    browser,
  }) => {
    ensureDirs();

    const metrics: Metric[] = [];
    let peakHeapMB = 0;
    let consoleErrors = 0;
    const testStart = Date.now();

    // Track console errors throughout the test
    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors++;
    });

    // Open a CDP session for Performance.getMetrics
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("Performance.enable");

    const timestamp = Date.now();
    const testEmail = `dogfood+${timestamp}@softtrack.test`;
    const testPassword = "Test1234!";
    const testDisplayName = "Dogfood Bot";
    const projectName = "Dogfood Project";
    const projectSlug = `dogfood-${timestamp}`;
    const pipelineName = "E2E Pipeline";
    const pipelineSlug = `e2e-${timestamp}`;

    // -----------------------------------------------------------------------
    // Step 1: Login page
    // -----------------------------------------------------------------------
    const step1Start = Date.now();
    await page.goto("/#/login");
    await waitForStable(page);

    const s1 = await capture(page, cdp, "01-login-page");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s1.heapMB), unit: "megabytes", context: "01-login-page" },
      { name: "dom_node_count", metric_type: "numeric", value: s1.domNodes, unit: "count", context: "01-login-page" },
      { name: "page_load_time_ms", metric_type: "duration", value: Date.now() - step1Start, unit: "milliseconds", context: "01-login-page" }
    );
    peakHeapMB = Math.max(peakHeapMB, s1.heapMB);

    // -----------------------------------------------------------------------
    // Step 2: Register new user
    // -----------------------------------------------------------------------
    // Switch to register mode
    await page.getByTestId("auth-toggle").click();
    await page.waitForTimeout(300);

    // Fill registration form using data-testid selectors
    await page.getByTestId("input-display-name").locator("input").fill(testDisplayName);
    await page.getByTestId("input-email").locator("input").fill(testEmail);
    await page.getByTestId("input-password").locator("input").fill(testPassword);

    await page.getByTestId("auth-submit").click();
    await waitForStable(page);

    // After successful registration we land on project list
    await expect(page.getByRole("heading", { name: "Projects" })).toBeVisible({ timeout: 10_000 });

    const s2 = await capture(page, cdp, "02-register-success");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s2.heapMB), unit: "megabytes", context: "02-register-success" },
      { name: "dom_node_count", metric_type: "numeric", value: s2.domNodes, unit: "count", context: "02-register-success" }
    );
    peakHeapMB = Math.max(peakHeapMB, s2.heapMB);

    // -----------------------------------------------------------------------
    // Step 3: Project list (may or may not be empty depending on server state)
    // -----------------------------------------------------------------------
    const step3Start = Date.now();
    // Just wait for the page to be ready — don't assert empty state
    // since the server may have pre-existing projects
    await page.waitForTimeout(500);

    const s3 = await capture(page, cdp, "03-project-list-empty");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s3.heapMB), unit: "megabytes", context: "03-project-list-empty" },
      { name: "dom_node_count", metric_type: "numeric", value: s3.domNodes, unit: "count", context: "03-project-list-empty" },
      { name: "page_load_time_ms", metric_type: "duration", value: Date.now() - step3Start, unit: "milliseconds", context: "03-project-list-empty" }
    );
    peakHeapMB = Math.max(peakHeapMB, s3.heapMB);

    // -----------------------------------------------------------------------
    // Step 4: Create project
    // -----------------------------------------------------------------------
    await page.getByTestId("new-project-btn").click();
    await page.waitForTimeout(300);

    await page.getByTestId("input-project-name").locator("input").fill(projectName);
    await page.getByTestId("input-project-slug").locator("input").fill(projectSlug);
    await page.getByTestId("input-project-description").locator("input").fill("Automated dogfood E2E test project");

    await page.getByTestId("create-project-btn").click();
    await waitForStable(page);

    // Modal should close and project card should appear (filter by unique slug)
    await expect(page.getByTestId("project-card").filter({ hasText: projectSlug })).toBeVisible({ timeout: 10_000 });

    const s4 = await capture(page, cdp, "04-project-created");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s4.heapMB), unit: "megabytes", context: "04-project-created" },
      { name: "dom_node_count", metric_type: "numeric", value: s4.domNodes, unit: "count", context: "04-project-created" }
    );
    peakHeapMB = Math.max(peakHeapMB, s4.heapMB);

    // -----------------------------------------------------------------------
    // Step 4b: Add known viewer so dogfood results are accessible
    // -----------------------------------------------------------------------
    const viewerEmail = process.env.SOFTTRACK_VIEWER_EMAIL || "jedimemo@gmail.com";
    {
      try {
        const addViewerResult = await page.evaluate(
          async ({ slug, email }: { slug: string; email: string }) => {
            const token = localStorage.getItem("softtrack_token");
            if (!token) return { ok: false, error: "no token" };
            const resp = await fetch(
              `http://localhost:3000/api/projects/${slug}/members`,
              {
                method: "POST",
                headers: {
                  "Content-Type": "application/json",
                  Authorization: `Bearer ${token}`,
                },
                body: JSON.stringify({ email, role: "viewer" }),
              }
            );
            const body = await resp.text();
            return { ok: resp.ok, status: resp.status, body };
          },
          { slug: projectSlug, email: viewerEmail }
        );
        console.log(
          `Add viewer (${viewerEmail}): ${addViewerResult.ok ? "success" : `failed ${addViewerResult.status}`}`
        );
      } catch (e) {
        console.log(`Add viewer skipped: ${e}`);
      }
    }

    // -----------------------------------------------------------------------
    // Step 5: Project overview
    // -----------------------------------------------------------------------
    const step5Start = Date.now();
    // Click the project card to navigate to overview (filter by unique slug)
    await page.getByTestId("project-card").filter({ hasText: projectSlug }).click();
    await waitForStable(page);

    await expect(page.getByRole("heading", { name: projectName })).toBeVisible({ timeout: 10_000 });

    const s5 = await capture(page, cdp, "05-project-overview");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s5.heapMB), unit: "megabytes", context: "05-project-overview" },
      { name: "dom_node_count", metric_type: "numeric", value: s5.domNodes, unit: "count", context: "05-project-overview" },
      { name: "page_load_time_ms", metric_type: "duration", value: Date.now() - step5Start, unit: "milliseconds", context: "05-project-overview" }
    );
    peakHeapMB = Math.max(peakHeapMB, s5.heapMB);

    // -----------------------------------------------------------------------
    // Step 6: Pipeline list
    // -----------------------------------------------------------------------
    const step6Start = Date.now();
    // Use sidebar nav via data-testid
    await page.getByTestId("nav-pipelines").click();
    await waitForStable(page);

    await expect(page.getByRole("heading", { name: "Pipelines" })).toBeVisible({ timeout: 10_000 });

    const s6 = await capture(page, cdp, "06-pipeline-list");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s6.heapMB), unit: "megabytes", context: "06-pipeline-list" },
      { name: "dom_node_count", metric_type: "numeric", value: s6.domNodes, unit: "count", context: "06-pipeline-list" },
      { name: "page_load_time_ms", metric_type: "duration", value: Date.now() - step6Start, unit: "milliseconds", context: "06-pipeline-list" }
    );
    peakHeapMB = Math.max(peakHeapMB, s6.heapMB);

    // -----------------------------------------------------------------------
    // Step 7: Create pipeline
    // -----------------------------------------------------------------------
    await page.getByTestId("new-pipeline-btn").click();
    await page.waitForTimeout(300);

    await page.getByTestId("input-pipeline-name").locator("input").fill(pipelineName);
    await page.getByTestId("input-pipeline-slug").locator("input").fill(pipelineSlug);
    await page.getByTestId("input-pipeline-description").locator("input").fill("Automated dogfood pipeline");

    await page.getByTestId("create-pipeline-btn").click();
    await waitForStable(page);

    await expect(page.getByText(pipelineName)).toBeVisible({ timeout: 10_000 });

    const s7 = await capture(page, cdp, "07-pipeline-created");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s7.heapMB), unit: "megabytes", context: "07-pipeline-created" },
      { name: "dom_node_count", metric_type: "numeric", value: s7.domNodes, unit: "count", context: "07-pipeline-created" }
    );
    peakHeapMB = Math.max(peakHeapMB, s7.heapMB);

    // -----------------------------------------------------------------------
    // Step 8: Pipeline detail (View Runs)
    // -----------------------------------------------------------------------
    const step8Start = Date.now();
    await page.getByTestId("view-runs-btn").click();
    await waitForStable(page);

    await expect(page.getByText(pipelineName)).toBeVisible({ timeout: 10_000 });

    const s8 = await capture(page, cdp, "08-pipeline-detail");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s8.heapMB), unit: "megabytes", context: "08-pipeline-detail" },
      { name: "dom_node_count", metric_type: "numeric", value: s8.domNodes, unit: "count", context: "08-pipeline-detail" },
      { name: "page_load_time_ms", metric_type: "duration", value: Date.now() - step8Start, unit: "milliseconds", context: "08-pipeline-detail" }
    );
    peakHeapMB = Math.max(peakHeapMB, s8.heapMB);

    // -----------------------------------------------------------------------
    // Step 9: Compare setup
    // -----------------------------------------------------------------------
    const step9Start = Date.now();
    await hashNavigate(page, `#/${projectSlug}/pipelines/${pipelineSlug}/compare`);

    await expect(page.getByRole("heading", { name: "Compare Runs" })).toBeVisible({ timeout: 10_000 });

    const s9 = await capture(page, cdp, "09-compare-setup");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s9.heapMB), unit: "megabytes", context: "09-compare-setup" },
      { name: "dom_node_count", metric_type: "numeric", value: s9.domNodes, unit: "count", context: "09-compare-setup" },
      { name: "page_load_time_ms", metric_type: "duration", value: Date.now() - step9Start, unit: "milliseconds", context: "09-compare-setup" }
    );
    peakHeapMB = Math.max(peakHeapMB, s9.heapMB);

    // -----------------------------------------------------------------------
    // Step 10: Settings
    // -----------------------------------------------------------------------
    const step10Start = Date.now();
    // Use sidebar nav via data-testid
    await page.getByTestId("nav-settings").click();
    await waitForStable(page);

    await expect(page.getByRole("heading", { name: "Project Settings" })).toBeVisible({ timeout: 10_000 });

    const s10 = await capture(page, cdp, "10-settings");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s10.heapMB), unit: "megabytes", context: "10-settings" },
      { name: "dom_node_count", metric_type: "numeric", value: s10.domNodes, unit: "count", context: "10-settings" },
      { name: "page_load_time_ms", metric_type: "duration", value: Date.now() - step10Start, unit: "milliseconds", context: "10-settings" }
    );
    peakHeapMB = Math.max(peakHeapMB, s10.heapMB);

    // -----------------------------------------------------------------------
    // Step 11: API Keys (empty)
    // -----------------------------------------------------------------------
    const step11Start = Date.now();
    await page.getByTestId("nav-api-keys").click();
    await waitForStable(page);

    await expect(page.getByRole("heading", { name: "API Keys" })).toBeVisible({ timeout: 10_000 });

    const s11 = await capture(page, cdp, "11-api-keys-empty");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s11.heapMB), unit: "megabytes", context: "11-api-keys-empty" },
      { name: "dom_node_count", metric_type: "numeric", value: s11.domNodes, unit: "count", context: "11-api-keys-empty" },
      { name: "page_load_time_ms", metric_type: "duration", value: Date.now() - step11Start, unit: "milliseconds", context: "11-api-keys-empty" }
    );
    peakHeapMB = Math.max(peakHeapMB, s11.heapMB);

    // -----------------------------------------------------------------------
    // Step 12: Create API key
    // -----------------------------------------------------------------------
    await page.getByTestId("create-key-btn").click();
    await page.waitForTimeout(300);

    await page.getByTestId("input-key-name").locator("input").fill("Dogfood Test Key");
    await page.getByTestId("create-key-submit").click();
    await waitForStable(page);

    // The "API Key Created" modal should appear with the raw key
    await expect(page.getByText("Copy this key now")).toBeVisible({ timeout: 10_000 });

    const s12 = await capture(page, cdp, "12-api-key-created");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s12.heapMB), unit: "megabytes", context: "12-api-key-created" },
      { name: "dom_node_count", metric_type: "numeric", value: s12.domNodes, unit: "count", context: "12-api-key-created" }
    );
    peakHeapMB = Math.max(peakHeapMB, s12.heapMB);

    // Dismiss the key modal
    await page.getByTestId("key-done-btn").click();
    await page.waitForTimeout(300);

    // -----------------------------------------------------------------------
    // Step 13: Collapse sidebar
    // -----------------------------------------------------------------------
    await page.getByTestId("sidebar-toggle").click();
    await page.waitForTimeout(300);

    await capture(page, cdp, "13-sidebar-collapsed", false);

    // -----------------------------------------------------------------------
    // Step 14: Back to project list
    // -----------------------------------------------------------------------
    const step14Start = Date.now();
    // Expand sidebar first so we can navigate, or use navbar
    await page.getByTestId("sidebar-toggle").click();
    await page.waitForTimeout(200);

    // Use the navbar "Projects" link
    await hashNavigate(page, "#/");
    await expect(page.getByRole("heading", { name: "Projects" })).toBeVisible({ timeout: 10_000 });

    const s14 = await capture(page, cdp, "14-project-list-final");
    metrics.push(
      { name: "js_heap_used_mb", metric_type: "size", value: round(s14.heapMB), unit: "megabytes", context: "14-project-list-final" },
      { name: "dom_node_count", metric_type: "numeric", value: s14.domNodes, unit: "count", context: "14-project-list-final" },
      { name: "page_load_time_ms", metric_type: "duration", value: Date.now() - step14Start, unit: "milliseconds", context: "14-project-list-final" }
    );
    peakHeapMB = Math.max(peakHeapMB, s14.heapMB);

    // -----------------------------------------------------------------------
    // Aggregate metrics
    // -----------------------------------------------------------------------
    const totalDuration = Date.now() - testStart;

    metrics.push(
      { name: "console_error_count", metric_type: "numeric", value: consoleErrors, unit: "count" },
      { name: "total_test_duration_ms", metric_type: "duration", value: totalDuration, unit: "milliseconds" },
      { name: "peak_js_heap_mb", metric_type: "size", value: round(peakHeapMB), unit: "megabytes" }
    );

    // WASM binary size — look for the wasm file in the dist directory
    const wasmSize = getWasmSizeKB();
    if (wasmSize > 0) {
      metrics.push({
        name: "wasm_binary_size_kb",
        metric_type: "size",
        value: round(wasmSize),
        unit: "kilobytes",
      });
    }

    // Write metrics JSON
    fs.writeFileSync(
      path.join(OUTPUT_DIR, "metrics.json"),
      JSON.stringify(metrics, null, 2)
    );

    // -----------------------------------------------------------------------
    // Step 15: Upload runs & metrics to SoftTrack (dogfooding!)
    // -----------------------------------------------------------------------
    // Create 3 runs with varied metrics so we can test comparison views.
    // Run 1 = the actual metrics we just collected
    // Run 2 & 3 = synthetic variations to give meaningful comparison data
    const apiBase = "http://localhost:3000/api";
    const runIds: string[] = [];

    const uploadResult = await page.evaluate(
      async ({
        apiBase,
        projectSlug,
        pipelineSlug,
        metrics,
        wasmSize,
      }: {
        apiBase: string;
        projectSlug: string;
        pipelineSlug: string;
        metrics: Metric[];
        wasmSize: number;
      }) => {
        const token = localStorage.getItem("softtrack_token");
        if (!token) return { ok: false, error: "no auth token", runIds: [] };

        const headers = {
          "Content-Type": "application/json",
          Authorization: `Bearer ${token}`,
        };

        const runIds: string[] = [];
        const fakeShas = [
          "a1b2c3d4e5f6789012345678901234567890abcd",
          "b2c3d4e5f6789012345678901234567890abcdef",
          "c3d4e5f6789012345678901234567890abcdef01",
        ];

        // Collect only the "aggregate" metrics (no per-step context) for the
        // base run, plus a few key per-step ones
        const baseAggregates = metrics.filter(
          (m) =>
            !m.context ||
            m.context === "01-login-page" ||
            m.context === "14-project-list-final"
        );

        for (let i = 0; i < 3; i++) {
          // --- Create run ---
          const createResp = await fetch(
            `${apiBase}/projects/${projectSlug}/pipelines/${pipelineSlug}/runs`,
            {
              method: "POST",
              headers,
              body: JSON.stringify({
                commit_sha: fakeShas[i],
                branch: "main",
                metadata: { run_index: i, source: "dogfood-e2e" },
              }),
            }
          );
          if (!createResp.ok) {
            const body = await createResp.text();
            return {
              ok: false,
              error: `create run ${i}: HTTP ${createResp.status} ${body}`,
              runIds,
            };
          }
          const run = await createResp.json();
          runIds.push(run.id);

          // --- Build metrics for this run ---
          // Run 0 = real data, Run 1 = slightly worse, Run 2 = slightly better
          const multiplier = i === 0 ? 1.0 : i === 1 ? 1.15 : 0.92;
          const submitMetrics = baseAggregates.map((m) => ({
            name: m.name,
            metric_type: m.metric_type,
            value: Math.round(m.value * multiplier * 100) / 100,
            unit: m.unit,
            context: m.context || undefined,
          }));

          // Add WASM size (same across runs)
          if (wasmSize > 0) {
            submitMetrics.push({
              name: "wasm_binary_size_kb",
              metric_type: "size",
              value: Math.round(wasmSize * 100) / 100,
              unit: "kilobytes",
              context: undefined,
            });
          }

          // --- Submit metrics ---
          const metricsResp = await fetch(
            `${apiBase}/runs/${run.id}/metrics`,
            {
              method: "POST",
              headers,
              body: JSON.stringify({ metrics: submitMetrics }),
            }
          );
          if (!metricsResp.ok) {
            const body = await metricsResp.text();
            return {
              ok: false,
              error: `submit metrics run ${i}: HTTP ${metricsResp.status} ${body}`,
              runIds,
            };
          }

          // --- Complete the run ---
          const patchResp = await fetch(
            `${apiBase}/projects/${projectSlug}/pipelines/${pipelineSlug}/runs/${run.id}`,
            {
              method: "PATCH",
              headers,
              body: JSON.stringify({ status: i === 1 ? "failed" : "completed" }),
            }
          );
          if (!patchResp.ok) {
            const body = await patchResp.text();
            return {
              ok: false,
              error: `patch run ${i}: HTTP ${patchResp.status} ${body}`,
              runIds,
            };
          }
        }

        return { ok: true, error: null, runIds };
      },
      { apiBase, projectSlug, pipelineSlug, metrics, wasmSize }
    );

    if (uploadResult.ok) {
      console.log(
        `\nUploaded 3 runs to SoftTrack: ${uploadResult.runIds.join(", ")}`
      );

      // --- Upload screenshots to each run ---
      // We need to read files from disk, so we use Playwright's request API
      // (not page.evaluate which runs in the browser context).
      const authToken = await page.evaluate(() =>
        localStorage.getItem("softtrack_token")
      );
      const screenshotFiles = fs.readdirSync(SCREENSHOTS_DIR).filter((f: string) => f.endsWith(".png"));

      for (const runId of uploadResult.runIds) {
        let uploaded = 0;
        for (const file of screenshotFiles) {
          const filePath = path.join(SCREENSHOTS_DIR, file);
          const screenshotName = file.replace(".png", "");
          try {
            const resp = await page.request.post(
              `${apiBase}/runs/${runId}/screenshots`,
              {
                headers: { Authorization: `Bearer ${authToken}` },
                multipart: {
                  name: screenshotName,
                  workflow: "dogfood-e2e",
                  file: {
                    name: file,
                    mimeType: "image/png",
                    buffer: fs.readFileSync(filePath),
                  },
                },
              }
            );
            if (resp.ok()) uploaded++;
          } catch (e) {
            // Non-fatal — continue uploading others
          }
        }
        console.log(`  Run ${runId}: uploaded ${uploaded}/${screenshotFiles.length} screenshots`);
      }
    } else {
      console.log(`\nFailed to upload runs: ${uploadResult.error}`);
    }

    console.log(`\nDogfood E2E completed in ${totalDuration}ms`);
    console.log(`Screenshots: ${SCREENSHOTS_DIR}`);
    console.log(`Metrics: ${path.join(OUTPUT_DIR, "metrics.json")}`);
    console.log(`Console errors: ${consoleErrors}`);
    console.log(`Peak heap: ${round(peakHeapMB)} MB`);
  });
});

// ---------------------------------------------------------------------------
// Utility functions
// ---------------------------------------------------------------------------

function round(n: number): number {
  return Math.round(n * 100) / 100;
}

function getWasmSizeKB(): number {
  const distDir = path.resolve(
    __dirname,
    "../../crates/softtrack-web/dist"
  );
  try {
    const files = fs.readdirSync(distDir);
    const wasmFile = files.find((f: string) => f.endsWith(".wasm"));
    if (wasmFile) {
      const stat = fs.statSync(path.join(distDir, wasmFile));
      return stat.size / 1024;
    }
  } catch {
    // dist not found — skip
  }
  return 0;
}
