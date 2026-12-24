import { expect, seedAdminClinic, signInExisting, test } from "./support/fixtures";

test("el dueño emite un código y otra cuenta entra con él, una sola vez", async ({
  page,
  browser,
}) => {
  const clinic = seedAdminClinic();
  await signInExisting(page, clinic.ownerEmail);
  await page.goto("/my-clinics");
  await page.getByRole("button", { name: "Personal y solicitudes" }).click();
  await page.getByRole("button", { name: "Invitar con código" }).click();
  const code = await page.getByTestId("invitation-code").innerText();

  const context = await browser.newContext();
  const invited = await context.newPage();
  // Sin sesión: el enlace guarda el código y se canjea al entrar.
  await invited.goto(`/c/${clinic.subdomain}/unirse?codigo=${code}`);
  await expect(invited).toHaveURL(/\/login/);
  await signInExisting(invited, clinic.memberEmail);
  await invited.goto("/my-clinics");
  await expect(invited.getByRole("status").filter({ hasText: "ya eres parte de" })).toBeVisible();
  await expect(invited.getByText("Recepcionista · Activo")).toBeVisible();

  await invited.getByLabel("Código de invitación").fill(code);
  await invited.getByRole("button", { name: "Canjear" }).click();
  await expect(invited.getByRole("alert")).toContainText("no es válido");
  await context.close();

  await page.reload();
  await page.getByRole("button", { name: "Personal y solicitudes" }).click();
  await expect(page.getByTestId("invitations")).toContainText("Canjeada");
});
