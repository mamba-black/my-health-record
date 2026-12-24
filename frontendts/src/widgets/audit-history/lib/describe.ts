import { formatDay, formatSoles } from "$entities/subscription";
import type { AuditEventInfo } from "$shared/api";

const OPERATIONS: Record<string, string> = {
  AUDIT_LISTED: "Consultó el historial",
  CLINIC_VIEWED: "Consultó la clínica",
  CLINIC_SUSPENDED: "Suspendió la clínica",
  CLINIC_REACTIVATED: "Reactivó la clínica",
  CLINIC_DOMAIN_CHANGED: "Cambió el dominio",
  MEMBER_BLOCKED: "Bloqueó a una persona",
  MEMBER_UNBLOCKED: "Desbloqueó a una persona",
  MEMBER_INVITED: "Invitó a una persona",
  CLINIC_RENAMED: "Corrigió nombre o enlace",
  CLINIC_CREATED: "Creó la clínica",
  OWNER_CHANGED: "Cambió el dueño",
  SUPPORT_GRANTED: "Abrió soporte temporal",
  SUPPORT_REVOKED: "Cerró el soporte temporal",
  SUPPORT_CODE_SENT: "Envió un código de soporte",
  SUPPORT_VIEWED: "Vio la agenda como soporte",
  PLAN_LIMITS_CHANGED: "Cambió los límites de un plan",
  PLAN_CHANGED: "Cambió el plan",
  PAYMENT_PROOF_UPLOADED: "Subió un comprobante de pago",
  PAYMENT_PROOF_REJECTED: "Rechazó un comprobante",
  ACCOUNT_BLOCKED: "Bloqueó una cuenta",
  ACCOUNT_UNBLOCKED: "Desbloqueó una cuenta",
  PLAN_REQUESTED: "Pidió cambiar de plan",
  PLAN_REQUEST_APPROVED: "Aprobó el cambio de plan",
  PLAN_REQUEST_REJECTED: "Rechazó el cambio de plan",
  CLINIC_DATA_EXPORTED: "Exportó los datos de la clínica",
  PAYMENT_REGISTERED: "Registró un pago",
  PAYMENT_VOIDED: "Anuló un pago",
};

const FIELDS: Record<string, string> = {
  status: "Estado",
  domain: "Dominio",
  owner: "Dueño",
  name: "Nombre",
  subdomain: "Enlace",
  member: "Persona",
  role: "Rol",
  member_status: "Acceso",
  plan: "Plan",
  contracted_practitioners: "Médicos contratados",
  courtesy_through: "Cortesía hasta",
  covered_through: "Cubierto hasta",
  amount_cents: "Monto",
  method: "Medio",
  reference: "Referencia",
  period_start: "Cubre desde",
  period_end: "Cubre hasta",
};

const CODES: Record<string, string> = {
  PENDING_SETUP: "Pendiente de activación",
  ACTIVE: "Activa",
  SUSPENDED: "Suspendida",
  FREE: "Gratis",
  AGENDA: "Agenda",
  CLINIC: "Clínica",
  TRANSFER: "Transferencia",
  YAPE: "Yape",
  PLIN: "Plin",
  CASH: "Efectivo",
  OTHER: "Otro",
  OWNER: "Dueño",
  ADMIN: "Administrador",
  PRACTITIONER: "Médico",
  RECEPTIONIST: "Recepción",
  PENDING: "Pendiente",
  INVITED: "Invitado",
};
const CODED_FIELDS = new Set(["status", "plan", "method", "role", "member_status"]);

function valueText(field: string, value: string | undefined): string {
  if (!value) return "ninguno";
  if (field === "amount_cents") return formatSoles(value);
  if (CODED_FIELDS.has(field)) return CODES[value] ?? value;
  return /^\d{4}-\d{2}-\d{2}$/.test(value) ? formatDay(value) : value;
}

/** Nombre de la operación; una que el panel no conozca se muestra con su código. */
export const operationText = (event: AuditEventInfo): string =>
  OPERATIONS[event.operation] ?? event.operation;

/** Valores que cambiaron, como «Plan: Gratis → Agenda». */
export function changeTexts({ before, after }: AuditEventInfo): string[] {
  return Object.keys(FIELDS)
    .filter((field) => field in before || field in after)
    .filter((field) => before[field] !== after[field])
    .map((field) => {
      const next = valueText(field, after[field]);
      return field in before
        ? `${FIELDS[field]}: ${valueText(field, before[field])} → ${next}`
        : `${FIELDS[field]}: ${next}`;
    });
}
