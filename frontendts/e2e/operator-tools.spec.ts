import { expect, seedAdminClinic, signInExisting, test } from "./support/fixtures";
import { addOperator, disableOperator, signInOperator } from "./support/operator";

test("el operador cambia el dueño y bloquea y desbloquea una cuenta", async ({ page, browser }) => {
  const clinic = seedAdminClinic();
  await signInExisting(page, clinic.ownerEmail);
  await page.goto("/my-clinics");
  await expect(page.getByText("Dueño · Activo")).toBeVisible();

  const operator = addOperator();
  const context = await browser.newContext();
  const admin = await context.newPage();
  const confirm = async (name: string) => {
    const dialog = admin.getByRole("dialog");
    await dialog.getByRole("textbox", { name: /motivo/i }).fill("Prueba de punta a punta");
    await dialog.getByRole("button", { name, exact: true }).click();
    await expect(dialog).toBeHidden();
  };
  try {
    await signInOperator(admin, operator, `/admin/clinics/${clinic.organizationId}`);
    const owner = admin.locator(`[data-staff="${clinic.ownerEmail}"]`);

    await owner.getByRole("button", { name: "Bloquear cuenta" }).click();
    await confirm("Bloquear cuenta");
    await expect(owner).toContainText("Cuenta bloqueada");
    // La sesión abierta deja de valer al instante.
    await page.reload();
    await expect(page.getByText("Dueño · Activo")).toBeHidden();

    await owner.getByRole("button", { name: "Desbloquear cuenta" }).click();
    await confirm("Desbloquear cuenta");
    await expect(owner).not.toContainText("Cuenta bloqueada");

    await admin.getByRole("button", { name: "Cambiar dueño" }).click();
    await admin.getByRole("dialog").getByLabel("Correo").fill(clinic.memberEmail);
    await confirm("Cambiar dueño");
    await expect(admin.locator(`[data-staff="${clinic.memberEmail}"]`)).toContainText("Dueño · Activo");
  } finally {
    await context.close();
    disableOperator(operator);
  }
});
