import { readonly, writable } from "svelte/store";
import type { OperatorSession } from "../grpc/generated/api";

/**
 * Sesión del operador de la plataforma. Vive solo en memoria: recargar la página obliga
 * a ingresar otra vez. No tiene relación con la sesión de las clínicas.
 */
const session = writable<OperatorSession | null>(null);
/** Verdadero si la última sesión terminó sola (venció o el servidor la rechazó). */
const expired = writable(false);

let token: string | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;

function close(hasExpired: boolean) {
  clearTimeout(timer);
  token = null;
  session.set(null);
  expired.set(hasExpired);
}

export const operatorSession = readonly(session);
export const operatorSessionExpired = readonly(expired);
export const operatorToken = () => token;

export function openOperatorSession(opened: OperatorSession) {
  clearTimeout(timer);
  token = opened.accessToken;
  expired.set(false);
  session.set(opened);
  timer = setTimeout(expireOperatorSession, Number(opened.expiresAt) * 1000 - Date.now());
}

export const closeOperatorSession = () => close(false);
export const expireOperatorSession = () => close(true);
