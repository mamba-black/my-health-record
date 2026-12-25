import { expect, seedAdminClinic, signInExisting, test } from "./support/fixtures";

test("el dueño abre otra clínica en su red y otra independiente", async ({ page }) => {
  const clinic = seedAdminClinic();
  const suffix = crypto.randomUUID().slice(0, 8);
  await signInExisting(page, clinic.ownerEmail);
  await page.goto("/my-clinics");

  const create = async (name: string, link: string) => {
    await page.getByLabel("Nombre de la nueva clínica").fill(name);
    await page.getByLabel("Enlace de la nueva clínica").fill(link);
    await page.getByRole("button", { name: "Crear clínica" }).click();
  };

  await create(`Sede ${suffix}`, `sede-${suffix}`);
  await expect(page.locator("[data-membership]").filter({ hasText: `Sede ${suffix}` })).toContainText("Dueño");

  await page.getByRole("radio", { name: /Independiente/ }).check();
  await create(`Aparte ${suffix}`, `aparte-${suffix}`);
  const others = page.getByTestId("independent-clinics");
  await expect(others).toContainText(`Aparte ${suffix}`);
  // No se mezcla con las de la red.
  await expect(page.locator("[data-membership]").filter({ hasText: `Aparte ${suffix}` })).toHaveCount(0);

  await others.getByRole("button", { name: "Entrar" }).click();
  await expect(page).toHaveURL(/login/);
  await signInExisting(page, clinic.ownerEmail);
  await page.goto("/my-clinics");
  await expect(page.locator("[data-membership]").filter({ hasText: `Aparte ${suffix}` })).toContainText("Dueño");
  await expect(page.locator("[data-membership]").filter({ hasText: `Sede ${suffix}` })).toHaveCount(0);
  await expect(page.getByTestId("independent-clinics")).toContainText(`Sede ${suffix}`);
});
