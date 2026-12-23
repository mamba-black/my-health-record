import {
  expect,
  seed,
  signInAs,
  test,
  workerEmail,
} from "./support/fixtures";

// Portal del paciente (`/portal`): destino de la sesión del paciente.
const CLINIC = "/c/e2e-clinica";

test("El paciente entra al portal y, sin citas, ve el aviso vacío", async ({ page }, testInfo) => {
  await signInAs(page, "patient-complete", workerEmail("portal-vacio", testInfo.parallelIndex));

  await expect(page).toHaveURL(/\/portal$/);
  await expect(page.getByRole("heading", { name: /Mi Historial Clínico/ })).toBeVisible();
  await expect(page.getByText("No tienes citas próximas")).toBeVisible();
  await page.getByRole("link", { name: "Ver todas →" }).click();
  await expect(page).toHaveURL(/\/appointments$/);
});

test("Una cita reservada aparece en Próximas Citas del portal", async ({ page }, testInfo) => {
  const doctorEmail = workerEmail("portal-dra", testInfo.parallelIndex);
  seed("practitioner-scheduled", doctorEmail);
  const doctor = `Dra ${doctorEmail.split("@")[0]} Prueba`;
  await signInAs(page, "patient-complete", workerEmail("portal-cita", testInfo.parallelIndex));

  await page.goto(CLINIC);
  await page.getByRole("tab", { name: doctor }).click();
  const slot = page.getByTestId("slot-picker").locator("button[data-slot]").first();
  await expect(slot).toBeVisible();
  await slot.click();
  await expect(page.getByText("Tu cita quedó confirmada.")).toBeVisible();

  await page.goto("/portal");
  const upcoming = page.locator("section", { has: page.getByRole("heading", { name: "Próximas Citas" }) });
  await expect(upcoming.getByText(doctor)).toBeVisible();
  await expect(upcoming.getByText("No tienes citas próximas")).toBeHidden();
});

test("El QR de emergencia se abre y se cierra", async ({ page }, testInfo) => {
  await signInAs(page, "patient-complete", workerEmail("portal-qr", testInfo.parallelIndex));
  await expect(page).toHaveURL(/\/portal$/);

  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeHidden();
  await page.getByRole("button", { name: /QR Emergencia \(IPS\)/ }).click();
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("heading", { name: "QR de Emergencia (IPS)" })).toBeVisible();

  await dialog.getByRole("button", { name: "Cerrar" }).click();
  await expect(dialog).toBeHidden();
});
