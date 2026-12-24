import { browser } from "$app/environment";

const CLINIC_KEY = "clinic_link";

/**
 * Recuerda la clínica por cuyo enlace (`/c/<subdominio>`) entró la persona: si crea
 * su cuenta, queda en la organización de esa clínica.
 */
export function rememberClinicLink(subdomain: string) {
  if (browser) sessionStorage.setItem(CLINIC_KEY, subdomain);
}

export function rememberedClinicLink(): string {
  return browser ? (sessionStorage.getItem(CLINIC_KEY) ?? "") : "";
}

export { clinicSubdomainFromHost, parseClinicInput } from "./host";

const SESSION_CLINIC_KEY = "session_clinic";
const RETURN_KEY = "return_to_clinic";

/** Clínica con la que se abrió la sesión; la llevan las llamadas que dependen de ella. */
export function rememberSessionClinic(subdomain: string) {
  if (!browser) return;
  if (subdomain) localStorage.setItem(SESSION_CLINIC_KEY, subdomain);
  else localStorage.removeItem(SESSION_CLINIC_KEY);
}

export function sessionClinic(): string {
  return browser ? (localStorage.getItem(SESSION_CLINIC_KEY) ?? "") : "";
}

/** La reserva quedó a medias: tras ingresar o registrarse se vuelve a la clínica. */
export function rememberReturnToClinic(subdomain: string) {
  if (browser) sessionStorage.setItem(RETURN_KEY, subdomain);
}

export function takeReturnToClinic(): string {
  if (!browser) return "";
  const subdomain = sessionStorage.getItem(RETURN_KEY) ?? "";
  sessionStorage.removeItem(RETURN_KEY);
  return subdomain;
}

const INVITE_KEY = "invite_code";

/** Código de invitación que trae el enlace, hasta que haya sesión para canjearlo. */
export function rememberInviteCode(code: string) {
  if (browser) sessionStorage.setItem(INVITE_KEY, code);
}

export function inviteCode(): string {
  return browser ? (sessionStorage.getItem(INVITE_KEY) ?? "") : "";
}

export function forgetInviteCode() {
  if (browser) sessionStorage.removeItem(INVITE_KEY);
}
