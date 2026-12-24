import { execFileSync } from "node:child_process";
import { createHmac } from "node:crypto";
import type { Page } from "@playwright/test";
import { PLATFORM_ENV } from "./config";
import { completeGoogle, googleToken, stubGoogleIdentity } from "./google";

export interface TestOperator {
  email: string;
  secret: string;
}

const operatorCommand = (...args: string[]) =>
  execFileSync("./target/debug/clickcare", ["operator", ...args], {
    cwd: "../backend",
    encoding: "utf8",
    env: { ...process.env, ...PLATFORM_ENV },
  });

/** Da de alta un operador con el comando real y lee el secreto de su URI. */
export function addOperator(): TestOperator {
  const email = `e2e.operador.${crypto.randomUUID()}@clickcare.test`;
  const secret = /[?&]secret=([A-Z2-7]+)/.exec(operatorCommand("add", email))?.[1];
  if (!secret) throw new Error("El alta no mostró el secreto");
  return { email, secret };
}

export const disableOperator = ({ email }: TestOperator) => operatorCommand("disable", email);

/** Código TOTP vigente (RFC 6238: SHA-1, 30 s, 6 dígitos). */
export function totp(secret: string): string {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  const bits = [...secret]
    .map((letter) => alphabet.indexOf(letter).toString(2).padStart(5, "0"))
    .join("");
  const key = Buffer.from((bits.match(/.{8}/g) ?? []).map((byte) => Number.parseInt(byte, 2)));
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30_000)));
  const digest = createHmac("sha1", key).update(counter).digest();
  const offset = digest[19] & 0x0f;
  return String((digest.readUInt32BE(offset) & 0x7fffffff) % 1_000_000).padStart(6, "0");
}

/** Abre el panel en `path` y elige la cuenta de Google. Falta enviar el código. */
export async function chooseOperatorAccount(page: Page, email: string, path = "/admin") {
  await stubGoogleIdentity(page);
  await page.goto(path);
  await page.waitForFunction(
    () => !!(window as Window & { completeGoogleSignIn?: unknown }).completeGoogleSignIn,
  );
  await completeGoogle(
    page,
    await googleToken({ email, claims: { sub: `google-${email}`, email_verified: true } }),
  );
}

export async function submitCode(page: Page, code: string) {
  await page.getByLabel("Código de tu app de autenticación").fill(code);
  await page.getByRole("button", { name: "Ingresar", exact: true }).click();
}

export async function signInOperator(page: Page, operator: TestOperator, path = "/admin") {
  await chooseOperatorAccount(page, operator.email, path);
  await submitCode(page, totp(operator.secret));
  await page.getByRole("button", { name: "Salir" }).waitFor();
}
