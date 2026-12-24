<script lang="ts">
import { onMount } from "svelte";
import {
  formatDay,
  formatSoles,
  PAYMENT_METHOD_LABELS,
  PLAN_LABELS,
  STAGE_LABELS,
  STAGE_STYLES,
} from "$entities/subscription";
import {
  clinicApi,
  type NetworkSubscriptionInfo,
  type PaymentProofInfo,
  ProofStatus,
  SubscriptionPlan,
  SubscriptionStage,
} from "$shared/api";
import { printHtml } from "$shared/lib";

let { organizationId, startOpen = false }: { organizationId: string; startOpen?: boolean } =
  $props();

const MAX_BYTES = 3 * 1024 * 1024;
const STATUSES: Record<number, string> = {
  [ProofStatus.PENDING]: "En revisión",
  [ProofStatus.APPROVED]: "Aprobado",
  [ProofStatus.REJECTED]: "Rechazado",
};

let open = $state(false);
let proofs = $state<PaymentProofInfo[]>([]);
let subscription = $state<NetworkSubscriptionInfo | null>(null);
let busy = $state(false);
let errorMessage = $state<string | null>(null);

async function run(action: () => Promise<{ proofs: PaymentProofInfo[] }>) {
  busy = true;
  errorMessage = null;
  try {
    proofs = (await action()).proofs;
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo completar la acción.";
  } finally {
    busy = false;
  }
}

// El aviso de vencimiento se ve sin abrir «Mi pago».
onMount(async () => {
  if (startOpen) {
    toggle();
    return;
  }
  try {
    subscription = await clinicApi.getMySubscription(organizationId);
  } catch {
    // Sin aviso: el error se muestra al abrir el panel.
  }
});

const warning = $derived.by(() => {
  if (!subscription?.coveredThrough) return null;
  const date = formatDay(subscription.coveredThrough);
  switch (subscription.stage) {
    case SubscriptionStage.GRACE:
      return `Tu pago venció el ${date}. Si no regularizas, la clínica quedará en solo lectura.`;
    case SubscriptionStage.READ_ONLY:
      return `Solo lectura por falta de pago (venció el ${date}): no se pueden crear ni reprogramar citas.`;
    case SubscriptionStage.TERMINATED:
      return `Servicio de baja por falta de pago (venció el ${date}). No se borró ningún dato.`;
    default:
      return null;
  }
});

function toggle() {
  open = !open;
  if (!open) return;
  void run(async () => {
    subscription = await clinicApi.getMySubscription(organizationId);
    return clinicApi.listPaymentProofs(organizationId);
  });
}

let wantedPlan = $state(SubscriptionPlan.AGENDA);
let wantedPractitioners = $state(1);

async function requestPlan(event: Event) {
  event.preventDefault();
  errorMessage = null;
  busy = true;
  try {
    const updated = await clinicApi.requestPlanChange(organizationId, wantedPlan, wantedPractitioners);
    // La respuesta no trae el consumo: se conserva el que ya se veía.
    subscription = { ...updated, usage: subscription?.usage };
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo enviar el pedido.";
  } finally {
    busy = false;
  }
}

async function receipt(paymentId: string) {
  errorMessage = null;
  try {
    printHtml((await clinicApi.getMyPaymentReceipt(organizationId, paymentId)).html);
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo generar la constancia.";
  }
}

async function upload(event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  if (file.size > MAX_BYTES) {
    errorMessage = "El archivo pasa de 3 MB.";
  } else {
    const content = new Uint8Array(await file.arrayBuffer());
    await run(() => clinicApi.uploadPaymentProof(organizationId, file.name, content));
  }
  input.value = "";
}
</script>

<button
  class="rounded-md border border-gray-300 px-4 py-2 text-sm font-medium text-gray-700 hover:bg-gray-50"
  onclick={toggle}
  type="button"
>
  Mi pago
</button>

{#if warning}
  <p class="order-last w-full rounded-md bg-amber-50 p-3 text-sm text-amber-900" role="status">
    {warning}
  </p>
{/if}

{#if open}
  <div class="order-last w-full rounded-md border border-gray-200 p-4 text-sm">
    {#if subscription}
      <p class="mb-3 text-gray-900">
        Plan <span class="font-medium">{PLAN_LABELS[subscription.plan]}</span>
        <span class="ml-2 rounded-md px-2 py-0.5 font-medium {STAGE_STYLES[subscription.stage]}">
          {STAGE_LABELS[subscription.stage]}
        </span>
        {#if subscription.plan !== SubscriptionPlan.FREE && subscription.coveredThrough}
          <span class="ml-2">Pagado hasta el {formatDay(subscription.coveredThrough)}</span>
        {/if}
      </p>
      {#if subscription.usage}
        {@const usage = subscription.usage}
        <p class="mb-4 text-gray-700" data-testid="plan-usage">
          Citas este mes: <span class="font-medium">{usage.appointmentsUsed}</span>
          {usage.appointmentsLimit === undefined ? "(sin límite)" : `de ${usage.appointmentsLimit}`}
          · Médicos activos: <span class="font-medium">{usage.activePractitioners}</span> de
          {usage.practitionersLimit}
        </p>
      {/if}
      <form class="mb-4 flex flex-wrap items-center gap-2" onsubmit={requestPlan}>
        <span class="font-medium text-gray-700">Cambiar de plan:</span>
        <select aria-label="Plan que quieres" bind:value={wantedPlan} class="rounded-md border border-gray-300 px-2 py-1">
          <option value={SubscriptionPlan.AGENDA}>{PLAN_LABELS[SubscriptionPlan.AGENDA]}</option>
          <option value={SubscriptionPlan.FREE}>{PLAN_LABELS[SubscriptionPlan.FREE]}</option>
        </select>
        <label class="text-gray-700">
          Médicos
          <input bind:value={wantedPractitioners} class="ml-1 w-20 rounded-md border border-gray-300 px-2 py-1" min="1" type="number" />
        </label>
        <button class="rounded-md border border-cyan-600 px-3 py-1 text-cyan-700 disabled:opacity-50" disabled={busy} type="submit">
          Pedir cambio
        </button>
      </form>
      {#if subscription.planRequest}
        {@const request = subscription.planRequest}
        <p class="mb-4 text-gray-700" data-testid="plan-request">
          Pediste el plan {PLAN_LABELS[request.plan]} con {request.contractedPractitioners} médico(s):
          {#if request.rejectReason === undefined}
            <span class="font-medium">en revisión</span>.
          {:else}
            <span class="font-medium text-red-700">rechazado</span> ({request.rejectReason}).
          {/if}
        </p>
      {/if}
      {#if subscription.payments.length > 0}
        <h3 class="font-medium text-gray-700">Mis pagos</h3>
        <ul class="mb-4 divide-y divide-gray-100">
          {#each subscription.payments as payment (payment.id)}
            <li class="flex flex-wrap items-center justify-between gap-2 py-2">
              <span>
                {formatDay(payment.paidOn)} · {formatSoles(payment.amountCents)} ·
                {PAYMENT_METHOD_LABELS[payment.method]} · {formatDay(payment.periodStart)} –
                {formatDay(payment.periodEnd)}
              </span>
              <button class="cursor-pointer text-cyan-700 underline" onclick={() => receipt(payment.id)} type="button">
                Constancia
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
    <label class="block font-medium text-gray-700">
      Sube tu constancia de pago (PDF o foto, hasta 3 MB)
      <input accept="application/pdf,image/png,image/jpeg" class="mt-2 block font-normal" disabled={busy} onchange={upload} type="file" />
    </label>
    {#if errorMessage}<p class="mt-2 text-red-700" role="alert">{errorMessage}</p>{/if}
    <ul class="mt-3 divide-y divide-gray-100">
      {#each proofs as proof (proof.id)}
        <li class="py-2">
          {new Date(Number(proof.createdAt) * 1000).toLocaleDateString("es-PE")} · {proof.fileName} ·
          <span class="font-medium">{STATUSES[proof.status]}</span>
          {#if proof.rejectReason}<span class="block text-red-700">{proof.rejectReason}</span>{/if}
        </li>
      {/each}
    </ul>
  </div>
{/if}
