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
