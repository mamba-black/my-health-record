import { expect, seedAdminClinic, signInExisting, test } from "./support/fixtures";
import { addOperator, disableOperator, signInOperator } from "./support/operator";

test("el dueño pide cambiar de plan y el operador lo aprueba", async ({ page, browser }) => {
  const clinic = seedAdminClinic();
  await signInExisting(page, clinic.ownerEmail);
  await page.goto("/my-clinics");
  await page.getByRole("button", { name: "Mi pago" }).click();
  await page.getByLabel("Médicos", { exact: true }).fill("3");
  await page.getByRole("button", { name: "Pedir cambio" }).click();
  await expect(page.getByTestId("plan-request")).toContainText("en revisión");

  const operator = addOperator();
  const context = await browser.newContext();
  const admin = await context.newPage();
  try {
    await signInOperator(admin, operator, `/admin/clinics/${clinic.organizationId}`);
    await admin.getByRole("button", { name: "Aprobar pedido" }).click();
    await expect(admin.getByTestId("plan")).toHaveText("Agenda");
    await expect(admin.getByRole("button", { name: "Aprobar pedido" })).toBeHidden();
  } finally {
    await context.close();
    disableOperator(operator);
  }
});
