import dayjs from "dayjs";
import {
  type NetworkSubscriptionInfo,
  type PaymentInfo,
  SubscriptionStage,
} from "$shared/api";

const LIMA = "America/Lima";
const soles = new Intl.NumberFormat("es-PE", { style: "currency", currency: "PEN" });
const moment = new Intl.DateTimeFormat("es-PE", {
  dateStyle: "medium",
  timeStyle: "short",
  timeZone: LIMA,
});

export const formatSoles = (cents: string): string => soles.format(Number(cents) / 100);

/** `2026-12-31` → `31/12/2026`. Es una fecha sin hora: no pasa por zonas horarias. */
export const formatDay = (day: string): string => day.split("-").reverse().join("/");

/** Segundos Unix en hora de Lima. */
export const formatMoment = (seconds: string): string => moment.format(Number(seconds) * 1000);

export const todayInLima = (): string =>
  new Intl.DateTimeFormat("en-CA", { timeZone: LIMA }).format(new Date());

/** Monto escrito en soles (`99`, `99.5`, `99,50`) a céntimos, o `null` si no es válido. */
export function solesToCents(text: string): string | null {
  const match = /^(\d{1,9})(?:[.,](\d{1,2}))?$/.exec(text.trim());
  if (!match) return null;
  const cents = Number(match[1]) * 100 + Number((match[2] ?? "").padEnd(2, "0"));
  return cents > 0 ? String(cents) : null;
}

/** Último día de un mes de servicio que empieza en `start`. */
export const monthFrom = (start: string): string =>
  dayjs(start).add(1, "month").subtract(1, "day").format("YYYY-MM-DD");

/**
 * Inicio sugerido del siguiente periodo: continúa la cobertura mientras la red opera;
 * tras perderla, empieza hoy.
 */
export function nextPeriodStart(subscription: NetworkSubscriptionInfo): string {
  const keepsService =
    subscription.stage === SubscriptionStage.CURRENT ||
    subscription.stage === SubscriptionStage.GRACE;
  return subscription.coveredThrough && keepsService
    ? dayjs(subscription.coveredThrough).add(1, "day").format("YYYY-MM-DD")
    : todayInLima();
}

export const isVoided = (payment: PaymentInfo): boolean => payment.voidedAt !== undefined;
