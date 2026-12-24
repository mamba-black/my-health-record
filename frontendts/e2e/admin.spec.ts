import type { Page } from "@playwright/test";
import { expect, seedAdminClinic, signInAs, test as base, workerEmail } from "./support/fixtures";
import {
  addOperator,
  chooseOperatorAccount,
  disableOperator,
  signInOperator,
  submitCode,
  type TestOperator,
  totp,
} from "./support/operator";

const test = base.extend<{ operator: TestOperator }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright exige desestructurar.
  operator: async ({}, use) => {
    const operator = addOperator();
    await use(operator);
    disableOperator(operator);
  },
});

const signOut = (page: Page) => page.getByRole("button", { name: "Salir" });
const day = (offset: number) => {
  const date = new Date(Date.now() + offset * 86_400_000);
  return new Intl.DateTimeFormat("en-CA", { timeZone: "America/Lima" }).format(date);
};
const shown = (date: string) => date.split("-").reverse().join("/");

test("el operador ingresa, y al recargar debe ingresar otra vez", async ({ page, operator }) => {
  await signInOperator(page, operator);

  await expect(page.getByRole("heading", { name: "Clínicas" })).toBeVisible();
  await expect(page.getByText(operator.email)).toBeVisible();
  const stored = await page.evaluate(() => JSON.stringify([{ ...localStorage }, { ...sessionStorage }]));
  expect(stored).not.toContain("eyJ");

  await page.reload();
  await expect(page.getByRole("heading", { name: "Administración de ClickCare" })).toBeVisible();
  await expect(signOut(page)).toBeHidden();
});

test("un código equivocado y una cuenta ajena se rechazan igual", async ({ page, operator }) => {
  const rejection = page.getByRole("alert").filter({ hasText: "No se pudo ingresar" });
  await chooseOperatorAccount(page, operator.email);
  await submitCode(page, totp(operator.secret) === "000000" ? "111111" : "000000");
  await expect(rejection).toBeVisible();
  await expect(signOut(page)).toBeHidden();
  const message = await rejection.textContent();

  // Se puede corregir el código sin elegir la cuenta otra vez.
  await submitCode(page, totp(operator.secret));
  await expect(signOut(page)).toBeVisible();

  await chooseOperatorAccount(page, `nadie.${crypto.randomUUID()}@clickcare.test`);
  await submitCode(page, "123456");
  await expect(rejection).toHaveText(message ?? "");
});

test("la sesión vence a los 30 minutos", async ({ page, operator }) => {
  await page.clock.install();
  await signInOperator(page, operator);
  await page.clock.fastForward("31:00");

  await expect(page.getByText("Tu sesión terminó.")).toBeVisible();
  await expect(signOut(page)).toBeHidden();
});

test("un operador desactivado pierde la sesión en su siguiente petición", async ({ page }) => {
  const operator = addOperator();
  await signInOperator(page, operator);
  disableOperator(operator);

  await page.getByRole("button", { name: "Buscar" }).click();
  await expect(page.getByText("Tu sesión terminó.")).toBeVisible();
});

test("la sesión de una clínica no abre el panel ni se cierra con él", async ({
  page,
  operator,
}, testInfo) => {
  await signInAs(page, "practitioner-active", workerEmail("panel", testInfo.parallelIndex));
  await page.goto("/admin");
  await expect(page.getByRole("heading", { name: "Administración de ClickCare" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Cerrar sesión" })).toBeHidden();

  await signInOperator(page, operator);
  await signOut(page).click();
  await page.goto("/my-clinics");
  await expect(page.getByRole("button", { name: "Cerrar sesión" })).toBeVisible();
});

test("una sesión de clínica vencida no saca al operador del panel", async ({ page, operator }) => {
  await page.addInitScript(() => {
    localStorage.setItem("auth_token", "token-vencido");
    localStorage.setItem("auth_refresh", "renovacion-invalida");
  });
  await signInOperator(page, operator);
  // La sesión de la clínica ya se cerró por no poder renovarse.
  await expect.poll(() => page.evaluate(() => localStorage.getItem("auth_token"))).toBeNull();
  await page.getByRole("button", { name: "Buscar" }).click();

  await expect(page).toHaveURL("/admin");
  await expect(signOut(page)).toBeVisible();
});

test("el operador cambia el plan, registra un pago y lo anula", async ({ page, operator }) => {
  const clinic = seedAdminClinic();
  await signInOperator(page, operator);
  await page.getByLabel("Buscar clínica").fill(clinic.taxId);
  await page.getByRole("button", { name: "Buscar" }).click();
  await expect(page.getByRole("row")).toHaveCount(2);
  await expect(page.getByRole("row").last()).toContainText("Gratis");
  await page.getByRole("link", { name: clinic.name }).click();
  await expect(page.getByText(clinic.ownerEmail, { exact: true })).toBeVisible();
  await expect(page.getByText("0 médicos activos · 0 citas este mes")).toHaveCount(2);

  await page.getByRole("button", { name: "Cambiar plan" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Plan").selectOption({ label: "Agenda" });
  await dialog.getByLabel("Médicos contratados").fill("2");
  await expect(dialog.getByRole("button", { name: "Cambiar plan" })).toBeDisabled();
  await dialog.getByLabel("Motivo").fill("Contrató Agenda");
  await dialog.getByRole("button", { name: "Cambiar plan" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByTestId("plan")).toHaveText("Agenda");
  await expect(page.getByTestId("stage")).toHaveText("En gracia");

  await page.getByRole("button", { name: "Registrar pago" }).click();
  const form = page.getByRole("form", { name: "Registrar pago" });
  await expect(form.getByLabel("Cubre desde")).toHaveValue(day(0));
  await form.getByLabel("Monto").fill("99.999");
  await form.getByLabel("Medio").selectOption({ label: "Yape" });
  await form.getByLabel("Referencia").fill(clinic.taxId);
  await form.getByLabel("Cubre hasta").fill(day(30));
  await form.getByRole("button", { name: "Guardar pago" }).click();
  await expect(form.getByRole("alert")).toContainText("Escribe el monto");
  await form.getByLabel("Monto").fill("149,5");
  await form.getByRole("button", { name: "Guardar pago" }).click();
  await expect(form).toBeHidden();
  await expect(page.getByTestId("stage")).toHaveText("Al día");
  await expect(page.getByTestId("covered")).toHaveText(shown(day(30)));
  await expect(page.getByRole("cell", { name: /149\.50/ })).toBeVisible();

  await page.getByRole("button", { name: `Anular el pago ${clinic.taxId}` }).click();
  await dialog.getByLabel("Motivo").fill("Monto equivocado");
  await dialog.getByRole("button", { name: "Anular pago" }).click();
  await expect(page.getByText("Anulado: Monto equivocado")).toBeVisible();
  await expect(page.getByTestId("stage")).toHaveText("En gracia");

  await page.getByRole("button", { name: "Ver historial" }).click();
  await expect(page.getByText("Plan: Gratis → Agenda")).toBeVisible();
  // Al registrarlo y al anularlo.
  await expect(page.getByText(/Monto: S\/\s*149\.50/)).toHaveCount(2);
  await expect(page.getByText("Motivo: Monto equivocado")).toBeVisible();

  // Volver conserva la búsqueda.
  await page.goBack();
  await expect(page.getByLabel("Buscar clínica")).toHaveValue(clinic.taxId);
  await expect(page.getByRole("row").last()).toContainText("En gracia");
});

test("el operador suspende con motivo, reactiva y cambia el dominio", async ({ page, operator }) => {
  const clinic = seedAdminClinic();
  const other = seedAdminClinic();
  const domain = `${clinic.taxId}.example.com`;
  // Entrar por la dirección de la clínica pide ingresar y se queda en ella.
  await signInOperator(page, operator, `/admin/clinics/${clinic.organizationId}`);
  await expect(page.getByRole("heading", { name: clinic.name, level: 1 })).toBeVisible();

  await page.getByRole("button", { name: "Suspender" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("button", { name: "Suspender clínica" })).toBeDisabled();
  await dialog.getByLabel("Motivo").fill("Documentos falsos");
  await dialog.getByRole("button", { name: "Suspender clínica" }).click();
  await expect(page.getByTestId("clinic-status")).toHaveText("Clínica suspendida");
  await expect(page.getByText("Motivo: Documentos falsos")).toBeVisible();

  await page.getByRole("button", { name: "Reactivar" }).click();
  await dialog.getByLabel("Motivo").fill("Regularizó");
  await dialog.getByRole("button", { name: "Reactivar clínica" }).click();
  await expect(page.getByTestId("clinic-status")).toHaveText("Clínica activa");

  const setDomain = async (value: string) => {
    await page.getByRole("button", { name: "Cambiar dominio" }).click();
    await dialog.getByLabel("Dominio").fill(value);
    await dialog.getByLabel("Motivo").fill("Lo pidió la dueña");
    await dialog.getByRole("button", { name: /^(Guardar|Quitar) dominio$/ }).click();
  };
  await setDomain(domain);
  await expect(page.getByTestId("domain")).toHaveText(domain);

  // Otra clínica no puede tomarlo: el error queda en la ventana.
  await page.getByRole("link", { name: "← Clínicas" }).click();
  await page.getByRole("link", { name: other.name }).click();
  await setDomain(domain);
  await expect(dialog.getByRole("alert")).toHaveText("Otra clínica ya usa ese dominio");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(page.getByTestId("domain")).toHaveText("—");
});

test("el operador bloquea, invita y cambia el dueño de una clínica", async ({ page, operator }) => {
  const clinic = seedAdminClinic();
  await signInOperator(page, operator, `/admin/clinics/${clinic.organizationId}`);
  const owner = page.locator(`li[data-staff="${clinic.ownerEmail}"]`);
  const member = page.locator(`li[data-staff="${clinic.memberEmail}"]`);
  const confirm = async (button: string) => {
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Motivo").fill("Pedido de la clínica");
    await dialog.getByRole("button", { name: button, exact: true }).click();
  };

  await owner.getByRole("button", { name: "Bloquear", exact: true }).click();
  await confirm("Bloquear");
  await expect(page.getByRole("dialog").getByRole("alert")).toContainText("único dueño");
  await page.getByRole("button", { name: "Cancelar" }).click();

  await page.getByRole("button", { name: "Invitar persona" }).click();
  await page.getByLabel("Correo").fill(clinic.memberEmail);
  await confirm("Enviar invitación");
  await expect(member).toContainText("Recepción · Invitado");

  await page.getByRole("button", { name: "Cambiar dueño" }).click();
  await page.getByLabel("Correo").fill(clinic.memberEmail);
  await confirm("Cambiar dueño");
  await expect(member.filter({ hasText: "Dueño · Activo" })).toBeVisible();
  await expect(owner).toContainText("Dueño · Bloqueado");

  await owner.getByRole("button", { name: "Desbloquear", exact: true }).click();
  await confirm("Desbloquear");
  await expect(owner).toContainText("Dueño · Activo");

  await page.getByRole("button", { name: "Invitar persona" }).click();
  await page.getByLabel("Correo").fill("no.existe@clickcare.test");
  await confirm("Enviar invitación");
  await expect(page.getByRole("dialog").getByRole("alert")).toContainText("No hay una cuenta");
});
