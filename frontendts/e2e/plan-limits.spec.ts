import { expect, seedAdminClinic, signInExisting, test } from "./support/fixtures";
import { addOperator, disableOperator, signInOperator } from "./support/operator";

// Límites de los planes: lo que ve el paciente, el dueño y el operador.
test("con el tope de citas alcanzado, el paciente no ve cupos y el dueño ve su consumo", async ({
  page,
}) => {
  const clinic = seedAdminClinic(50);
  await page.goto(`/c/${clinic.subdomain}`);
  await expect(page.getByText("Esta clínica no recibe reservas en línea por ahora.")).toBeVisible();

  await signInExisting(page, clinic.ownerEmail);
  await page.goto("/my-clinics");
  await page.getByRole("button", { name: "Mi pago" }).click();
  await expect(page.getByTestId("plan-usage")).toContainText("Citas este mes: 50 de 50");
});

test("el operador cambia el límite de citas del plan Gratis", async ({ page }) => {
  const operator = addOperator();
  try {
    await signInOperator(page, operator);
    await page.getByRole("button", { name: "Límites de los planes" }).click();
    const free = page.getByRole("listitem").filter({ hasText: "Gratis ·" });
    // El límite es de todas las clínicas: se sube y se deja como estaba.
    for (const appointments of ["60", "50"]) {
      await free.getByRole("button", { name: "Cambiar" }).click();
      const dialog = page.getByRole("dialog");
      await dialog.getByLabel("Citas al mes").fill(appointments);
      await dialog.getByLabel("Motivo").fill("Prueba de límites");
      await dialog.getByRole("button", { name: "Guardar límites" }).click();
      await expect(dialog).toBeHidden();
      await expect(free).toContainText(`${appointments} citas al mes`);
    }
  } finally {
    disableOperator(operator);
  }
});
