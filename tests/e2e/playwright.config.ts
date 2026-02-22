import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: ".",
  outputDir: "./output/test-results",
  timeout: 60_000,
  expect: { timeout: 10_000 },
  retries: 0,
  workers: 1,
  use: {
    baseURL: process.env.SOFTTRACK_FRONTEND_URL || "http://localhost:8081",
    browserName: "chromium",
    headless: true,
    screenshot: "off", // we take screenshots manually
    trace: "off",
  },
  projects: [
    {
      name: "dogfood",
      testMatch: "dogfood.spec.ts",
    },
  ],
});
