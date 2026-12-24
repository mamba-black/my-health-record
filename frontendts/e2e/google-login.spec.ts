import type { Page } from "@playwright/test";
import { expect, seed, test } from "./support/fixtures";
import {
  completeGoogle,
  googleToken,
  gotoLogin,
  signInWithGoogle,
  stubGoogleIdentity,
} from "./support/google";

// Correo fijo: la prueba deja la cuenta en un estado conocido antes de usarla.
const REGISTERED_EMAIL = "e2e.usuario@clickcare.test";

const logoutButton = (page: Page) =>
  page.getByRole("button", { name: "Cerrar sesión" });

test.beforeEach(async ({ page }) => {
  await stubGoogleIdentity(page);
});

test.describe("tokens rechazados por el backend", () => {
  const rejected = async (page: Page, idToken: string, reason: string) => {
    await signInWithGoogle(page, idToken);

    await expect(page.getByText(reason)).toBeVisible();
    await expect(page).toHaveURL("/login");
    await expect(logoutButton(page)).toBeHidden();
  };

  test("firma de una clave que Google no publicó", async ({ page }) => {
    const idToken = await googleToken({
      email: REGISTERED_EMAIL,
      signedByAttacker: true,
    });

    await rejected(page, idToken, /InvalidSignature/);
  });

  test("token expirado", async ({ page }) => {
    const idToken = await googleToken({
      email: REGISTERED_EMAIL,
      claims: { exp: Math.floor(Date.now() / 1000) - 3600 },
    });

    await rejected(page, idToken, /ExpiredSignature/);
  });

  test("token para otra aplicación", async ({ page }) => {
    const idToken = await googleToken({
      email: REGISTERED_EMAIL,
      claims: { aud: "otro-client-id" },
    });

    await rejected(page, idToken, /InvalidAudience/);
  });

  test("token de otro emisor", async ({ page }) => {
    const idToken = await googleToken({
      email: REGISTERED_EMAIL,
      claims: { iss: "https://evil.example.com" },
    });

    await rejected(page, idToken, /InvalidIssuer/);
  });
});

test("un usuario desconocido pasa al registro con su correo", async ({
  page,
}) => {
  const email = `e2e.desconocido.${crypto.randomUUID()}@clickcare.test`;

  await signInWithGoogle(page, await googleToken({ email }));

  await expect(page).toHaveURL("/signup");
  await expect(page.locator("#signup-email")).toHaveValue(email);
  await expect(logoutButton(page)).toBeHidden();
});

test("un usuario registrado entra directo sin campos opcionales de Google", async ({
  page,
}) => {
  // Cuenta de paciente con los datos que pide su acción habitual: entra sin aviso.
  seed("patient-complete", REGISTERED_EMAIL);

  // Google no garantiza `locale`, `name` ni `picture`: `googleToken` no los incluye.
  await signInWithGoogle(
    page,
    await googleToken({ email: REGISTERED_EMAIL }),
  );

  await expect(logoutButton(page)).toBeVisible();
  await expect(page).toHaveURL("/portal");
  await expect(page.getByText("Usuario", { exact: true })).toBeVisible();
  await expect(page.getByRole("alertdialog")).toBeHidden();
});

test("el acceso institucional pide la clínica cuando el host no la dice", async ({
  page,
}) => {
  await gotoLogin(page);
  await page.getByRole("button", { name: "Acceso Institucional" }).click();

  await completeGoogle(page, await googleToken({ email: REGISTERED_EMAIL }));

  await expect(page.getByText("Escribe tu clínica antes de continuar.")).toBeVisible();
  await expect(page).toHaveURL("/login");
});

test("un enlace pegado se envía como subdominio de la clínica", async ({ page }) => {
  await gotoLogin(page);
  await page.getByLabel("Tu clínica").fill("https://miclinica.clickcare.com/");
  const request = page.waitForRequest(/UserApi\/SignIn/);

  await completeGoogle(page, await googleToken({ email: REGISTERED_EMAIL }));

  expect((await request).headers()["x-subdomain"]).toBe("miclinica");
});

test("un dominio que ninguna clínica usa se rechaza", async ({ page }) => {
  await gotoLogin(page);
  await page.getByLabel("Tu clínica").fill("nadie-usa-esto.com");

  await completeGoogle(page, await googleToken({ email: REGISTERED_EMAIL }));

  await expect(page.getByText("No encontramos esa clínica.")).toBeVisible();
  await expect(page).toHaveURL("/login");
});
