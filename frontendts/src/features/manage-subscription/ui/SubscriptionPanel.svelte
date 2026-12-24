<script lang="ts">
import {
  formatDay,
  formatSoles,
  isVoided,
  PAYMENT_METHOD_LABELS,
  PLAN_LABELS,
  STAGE_LABELS,
  STAGE_STYLES,
} from "$entities/subscription";
import { type AdminClinic, type NetworkSubscriptionInfo, type PaymentInfo, platformApi, SubscriptionPlan } from "$shared/api";
import { ReasonDialog } from "$shared/ui";
import { printReceipt } from "../lib/receipt";
import ChangePlanDialog from "./ChangePlanDialog.svelte";
import PaymentForm from "./PaymentForm.svelte";

let {
  clinic,
  subscription,
  onchange,
}: {
  clinic: AdminClinic;
  subscription: NetworkSubscriptionInfo;
  onchange: (subscription: NetworkSubscriptionInfo) => void;
} = $props();

let changingPlan = $state(false);
let paying = $state(false);
let voiding = $state<PaymentInfo | null>(null);

let receiptError = $state<string | null>(null);
let rejecting = $state(false);
let reviewError = $state<string | null>(null);

async function approve() {
  reviewError = null;
  try {
    onchange(await platformApi.reviewPlanRequest(subscription.networkId));
  } catch (error) {
    reviewError = error instanceof Error ? error.message : "No se pudo aprobar el pedido.";
  }
}

async function receipt(payment: PaymentInfo) {
  receiptError = null;
  try {
    await printReceipt(clinic.organizationId, payment.id);
  } catch (error) {
    receiptError = error instanceof Error ? error.message : "No se pudo generar la constancia.";
  }
}

const isFree = $derived(subscription.plan === SubscriptionPlan.FREE);
const BUTTON =
  "cursor-pointer rounded-lg border px-4 py-2 text-sm font-medium focus:outline-none focus-visible:ring-2 focus-visible:ring-blue-500";
</script>

<section aria-labelledby="subscription-title">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <h2 class="text-lg font-semibold text-slate-900" id="subscription-title">Suscripción de la red</h2>
    <div class="flex flex-wrap gap-2">
      <button
        class="{BUTTON} border-slate-300 text-slate-700 hover:bg-slate-50"
        onclick={() => (changingPlan = true)}
        type="button"
      >
        Cambiar plan
      </button>
      {#if !isFree && !paying}
        <button
          class="{BUTTON} border-blue-600 bg-blue-600 text-white hover:bg-blue-700"
          onclick={() => (paying = true)}
          type="button"
        >
          Registrar pago
        </button>
      {/if}
    </div>
  </div>

  <dl class="mt-3 grid grid-cols-2 gap-4 text-sm sm:grid-cols-4">
    <div>
      <dt class="text-slate-500">Plan</dt>
      <dd class="mt-0.5 font-medium text-slate-900" data-testid="plan">{PLAN_LABELS[subscription.plan]}</dd>
    </div>
    <div>
      <dt class="text-slate-500">Etapa</dt>
      <dd class="mt-0.5">
        <span class="rounded-md px-2 py-0.5 font-medium {STAGE_STYLES[subscription.stage]}" data-testid="stage">
          {STAGE_LABELS[subscription.stage]}
        </span>
      </dd>
    </div>
    <div>
      <dt class="text-slate-500">Cubierto hasta</dt>
      <dd class="mt-0.5 font-medium text-slate-900 tabular-nums" data-testid="covered">
        {#if isFree}No vence{:else}{subscription.coveredThrough ? formatDay(subscription.coveredThrough) : "Sin pagos"}{/if}
      </dd>
    </div>
    <div>
      <dt class="text-slate-500">Médicos contratados</dt>
      <dd class="mt-0.5 font-medium text-slate-900 tabular-nums">{subscription.contractedPractitioners}</dd>
    </div>
  </dl>

  {#if subscription.planRequest && subscription.planRequest.rejectReason === undefined}
    <div class="mt-4 flex flex-wrap items-center gap-3 rounded-lg border border-amber-300 bg-amber-50 p-3 text-sm" data-testid="plan-request">
      <span>
        El dueño pide el plan {PLAN_LABELS[subscription.planRequest.plan]} con
        {subscription.planRequest.contractedPractitioners} médico(s).
      </span>
      <button class="{BUTTON} border-blue-600 bg-blue-600 text-white" onclick={approve} type="button">Aprobar pedido</button>
      <button class="{BUTTON} border-slate-300 bg-white text-slate-700" onclick={() => (rejecting = true)} type="button">Rechazar pedido</button>
      {#if reviewError}<span class="text-red-700" role="alert">{reviewError}</span>{/if}
    </div>
  {/if}

  {#if paying}
    <div class="mt-4">
      <PaymentForm {onchange} onclose={() => (paying = false)} {subscription} />
    </div>
  {/if}

  <h3 class="mt-6 text-sm font-semibold text-slate-900">Pagos</h3>
  {#if receiptError}<p class="mt-2 text-sm text-red-700" role="alert">{receiptError}</p>{/if}
  {#if subscription.payments.length === 0}
    <p class="mt-2 text-sm text-slate-500">
      {isFree ? "El plan Gratis no lleva pagos. Cambia el plan para registrar uno." : "Aún no hay pagos registrados."}
    </p>
  {:else}
    <div class="mt-2 overflow-x-auto">
      <table class="w-full min-w-160 text-left text-sm">
        <thead class="border-b border-slate-200 text-slate-500">
          <tr>
            <th class="py-2 pr-4 font-medium">Pagado</th>
            <th class="py-2 pr-4 font-medium">Periodo</th>
            <th class="py-2 pr-4 font-medium">Medio y referencia</th>
            <th class="py-2 pr-4 text-right font-medium">Monto</th>
            <th class="py-2"><span class="sr-only">Acciones</span></th>
          </tr>
        </thead>
        <tbody class="divide-y divide-slate-100">
          {#each subscription.payments as payment (payment.id)}
            {@const voided = isVoided(payment)}
            <tr class={voided ? "text-slate-500" : "text-slate-900"}>
              <td class="py-2 pr-4 tabular-nums">{formatDay(payment.paidOn)}</td>
              <td class="py-2 pr-4 tabular-nums">{formatDay(payment.periodStart)} – {formatDay(payment.periodEnd)}</td>
              <td class="py-2 pr-4">{PAYMENT_METHOD_LABELS[payment.method]} · <span class="break-all">{payment.reference}</span></td>
              <td class="py-2 pr-4 text-right tabular-nums" class:line-through={voided}>{formatSoles(payment.amountCents)}</td>
              <td class="py-2 text-right">
                {#if voided}
                  <span class="block max-w-56 text-left">Anulado: {payment.voidReason}</span>
                {:else}
                  <button
                    aria-label={`Constancia del pago ${payment.reference}`}
                    class="mr-3 cursor-pointer text-blue-700 underline"
                    onclick={() => receipt(payment)}
                    type="button"
                  >
                    Constancia
                  </button>
                  <button
                    aria-label={`Anular el pago ${payment.reference}`}
                    class="cursor-pointer text-red-700 underline"
                    onclick={() => (voiding = payment)}
                    type="button"
                  >
                    Anular
                  </button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

{#if rejecting}
  <ReasonDialog
    confirmLabel="Rechazar pedido"
    description="El dueño verá este motivo."
    onclose={() => (rejecting = false)}
    onconfirm={async (reason) =>
      onchange(await platformApi.reviewPlanRequest(subscription.networkId, reason))}
    title="Rechazar el cambio de plan"
  />
{/if}
{#if changingPlan}
  <ChangePlanDialog {onchange} onclose={() => (changingPlan = false)} {subscription} />
{/if}
{#if voiding}
  {@const payment = voiding}
  <ReasonDialog
    confirmLabel="Anular pago"
    danger
    description="No se puede deshacer. La cobertura se recalcula con los pagos restantes y la red puede cambiar de etapa."
    onclose={() => (voiding = null)}
    onconfirm={async (reason) => onchange(await platformApi.voidPayment(payment.id, reason))}
    title={`Anular ${formatSoles(payment.amountCents)} · ${payment.reference}`}
  />
{/if}
