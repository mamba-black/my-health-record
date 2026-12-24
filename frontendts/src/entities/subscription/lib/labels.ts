import { PaymentMethod, SubscriptionPlan, SubscriptionStage } from "$shared/api";

export const PLAN_LABELS: Record<SubscriptionPlan, string> = {
  [SubscriptionPlan.UNSPECIFIED]: "Sin plan",
  [SubscriptionPlan.FREE]: "Gratis",
  [SubscriptionPlan.AGENDA]: "Agenda",
  [SubscriptionPlan.CLINIC]: "Clínica",
};

export const STAGE_LABELS: Record<SubscriptionStage, string> = {
  [SubscriptionStage.UNSPECIFIED]: "Sin etapa",
  [SubscriptionStage.CURRENT]: "Al día",
  [SubscriptionStage.GRACE]: "En gracia",
  [SubscriptionStage.READ_ONLY]: "Solo lectura",
  [SubscriptionStage.TERMINATED]: "De baja",
};

export const STAGE_STYLES: Record<SubscriptionStage, string> = {
  [SubscriptionStage.UNSPECIFIED]: "bg-slate-100 text-slate-700",
  [SubscriptionStage.CURRENT]: "bg-emerald-50 text-emerald-800",
  [SubscriptionStage.GRACE]: "bg-amber-50 text-amber-800",
  [SubscriptionStage.READ_ONLY]: "bg-orange-100 text-orange-900",
  [SubscriptionStage.TERMINATED]: "bg-red-50 text-red-800",
};

export const PAYMENT_METHOD_LABELS: Record<PaymentMethod, string> = {
  [PaymentMethod.UNSPECIFIED]: "Sin medio",
  [PaymentMethod.TRANSFER]: "Transferencia",
  [PaymentMethod.YAPE]: "Yape",
  [PaymentMethod.PLIN]: "Plin",
  [PaymentMethod.CASH]: "Efectivo",
  [PaymentMethod.OTHER]: "Otro",
};
