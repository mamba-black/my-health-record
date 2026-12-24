export const BACKEND_PORT = 50052;
export const FAKE_GOOGLE_PORT = 50053;
export const FAKE_GOOGLE_URL = `http://localhost:${FAKE_GOOGLE_PORT}`;
export const E2E_GOOGLE_CLIENT_ID = "e2e-client-id";
/** Claves de operadores, solo para las pruebas: las usan el servidor y `clickcare operator`. */
export const PLATFORM_ENV = {
  PLATFORM_SESSION_SECRET: "e2e-".repeat(16),
  PLATFORM_TOTP_KEY: Buffer.alloc(32, 7).toString("base64"),
  PLATFORM_ALLOWED_HOSTS: "localhost",
};
