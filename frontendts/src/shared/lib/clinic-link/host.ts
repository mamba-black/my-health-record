const RESERVED = ["app", "api", "admin", "www", "static"];

/**
 * Subdominio de clínica en el host, solo si es del dominio principal (o `*.localhost`).
 * Vacío en el dominio principal, en otros dominios y en los subdominios de la plataforma.
 */
export function clinicSubdomainFromHost(hostname: string, baseDomain: string): string {
  const host = hostname.toLowerCase();
  const suffix = [`.${baseDomain.toLowerCase()}`, ".localhost"].find((s) => host.endsWith(s));
  if (!suffix) return "";
  const label = host.slice(0, -suffix.length);
  return label.includes(".") || RESERVED.includes(label) ? "" : label;
}

/** Lo que la persona escribió: un subdominio conocido, o un dominio propio por resolver. */
export type ClinicInput = { subdomain: string } | { domain: string } | null;

const LABEL = /^[a-z0-9]([a-z0-9-]*[a-z0-9])?$/;

/** Acepta `miclinica`, `miclinica.<dominio principal>`, `.../c/miclinica` o `miclinica.com`. */
export function parseClinicInput(text: string, baseDomain: string): ClinicInput {
  const value = text.trim().toLowerCase().replace(/^https?:\/\//, "");
  const link = value.match(/\/c\/([^/?#]+)/)?.[1];
  const host = value.split(/[/?#:]/)[0].replace(/^www\./, "");
  const label = link ?? (host.includes(".") ? clinicSubdomainFromHost(host, baseDomain) : host);
  if (label) return LABEL.test(label) && !RESERVED.includes(label) ? { subdomain: label } : null;
  const isOwnDomain = host.includes(".") && host.split(".").every((part) => LABEL.test(part));
  return isOwnDomain && host !== baseDomain.toLowerCase() ? { domain: host } : null;
}
