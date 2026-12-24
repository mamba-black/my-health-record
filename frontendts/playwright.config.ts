import { defineConfig, devices } from "@playwright/test";
import {
  BACKEND_PORT,
  E2E_GOOGLE_CLIENT_ID,
  FAKE_GOOGLE_URL,
  PLATFORM_ENV,
} from "./e2e/support/config";

const baseURL = "http://localhost:5174";
const backendURL = `http://localhost:${BACKEND_PORT}`;

// Los servidores nunca se reutilizan: uno que quedó vivo correría código viejo sin avisar.
export default defineConfig({
  testDir: "./e2e",
  testIgnore: ["**/test.spec.ts"],
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  reporter: [["list"], ["html", { open: "never" }]],
  use: {
    baseURL,
    locale: "es-PE",
    trace: "on-first-retry",
    screenshot: "only-on-failure",
  },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
  webServer: [
    {
      command: "bun e2e/support/fake-google.ts",
      url: `${FAKE_GOOGLE_URL}/certs`,
      reuseExistingServer: false,
    },
    {
      command: "cargo run -p clickcare --features test-support",
      cwd: "../backend",
      url: `${backendURL}/health`,
      reuseExistingServer: false,
      timeout: 300_000,
      env: {
        CLICKCARE_PORT: String(BACKEND_PORT),
        // El frontend e2e llama al backend directo desde su origen.
        CORS_ALLOWED_ORIGINS: baseURL,
        GOOGLE_JWKS_URL: `${FAKE_GOOGLE_URL}/certs`,
        PUBLIC_GOOGLE_CLIENT_ID: E2E_GOOGLE_CLIENT_ID,
        ...PLATFORM_ENV,
        // En `debug` el backend imprime credenciales.
        RUST_LOG: "info",
      },
    },
    {
      command: "bun run dev --port 5174 --strictPort",
      url: baseURL,
      reuseExistingServer: false,
      env: {
        VITE_CACHE_DIR: "node_modules/.vite-e2e",
        VITE_GRPC_API_URL: backendURL,
      },
    },
  ],
});
