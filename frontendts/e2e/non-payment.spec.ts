import { execFileSync } from "node:child_process";
import { expect, seedAdminClinic, signInExisting, test } from "./support/fixtures";

// Falta de pago: qué ve el paciente y el dueño, y la exportación de los datos.
test("en solo lectura no hay cupos, el dueño ve el aviso y puede exportar", async ({ page }) => {
  const clinic = seedAdminClinic(0, 30);
  await page.goto(`/c/${clinic.subdomain}`);
  await expect(page.getByText("Esta clínica no recibe reservas en línea por ahora.")).toBeVisible();

  await signInExisting(page, clinic.ownerEmail);
  await page.goto("/my-clinics");
  await expect(page.locator("[data-restriction]")).toContainText("solo lectura");
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "Exportar datos" }).click();
  const archive = await download;
  expect(archive.suggestedFilename()).toMatch(/^clickcare-panel-.+\.zip$/);
  const path = await archive.path();
  const read = (file: string) =>
    JSON.parse(execFileSync("unzip", ["-p", path, file], { encoding: "utf8" }));
  expect(read("manifiesto.json").organization_id).toBe(clinic.organizationId);
  expect(read("clinica.json")).toHaveLength(1);
  expect(read("personal.json")[0].email).toBe(clinic.ownerEmail);
  expect(read("citas.json")).toEqual([]);
});

test("de baja, el dueño llega a su pago abierto y puede exportar", async ({ page }) => {
  const clinic = seedAdminClinic(0, 100);
  await signInExisting(page, clinic.ownerEmail);
  await page.goto("/my-clinics");
  await expect(page.locator("[data-restriction]")).toContainText("de baja");
  await expect(page.getByText("Sube tu constancia de pago")).toBeVisible();
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "Exportar datos" }).click();
  await download;
});
