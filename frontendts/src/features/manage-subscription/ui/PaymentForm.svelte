<script lang="ts">
import {
  monthFrom,
  nextPeriodStart,
  PAYMENT_METHOD_LABELS,
  solesToCents,
  todayInLima,
} from "$entities/subscription";
import { type NetworkSubscriptionInfo, PaymentMethod, platformApi } from "$shared/api";

let {
  subscription,
  onchange,
  onclose,
}: {
  subscription: NetworkSubscriptionInfo;
  onchange: (subscription: NetworkSubscriptionInfo) => void;
  onclose: () => void;
} = $props();

const METHODS = [
  PaymentMethod.TRANSFER,
  PaymentMethod.YAPE,
  PaymentMethod.PLIN,
  PaymentMethod.CASH,
  PaymentMethod.OTHER,
];

// El formulario se monta al abrirlo: sugiere el mes siguiente a la cobertura actual.
// svelte-ignore state_referenced_locally
const suggestedStart = nextPeriodStart(subscription);
let amount = $state("");
let method = $state(PaymentMethod.TRANSFER);
let reference = $state("");
let paidOn = $state(todayInLima());
let periodStart = $state(suggestedStart);
let periodEnd = $state(monthFrom(suggestedStart));
let busy = $state(false);
let errorMessage = $state<string | null>(null);

async function submit(event: SubmitEvent) {
  event.preventDefault();
  if (busy) return;
  const amountCents = solesToCents(amount);
  if (!amountCents) {
    errorMessage = "Escribe el monto en soles, como 99.90.";
    return;
  }
  busy = true;
  errorMessage = null;
  try {
    onchange(
      await platformApi.registerPayment({
        networkId: subscription.networkId,
        amountCents,
        method,
        reference: reference.trim(),
        paidOn,
        periodStart,
        periodEnd,
      }),
    );
    onclose();
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo registrar el pago.";
  } finally {
    busy = false;
  }
}

const LABEL = "block text-sm font-medium text-slate-700";
const FIELD =
  "mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm font-normal focus:outline-none focus:ring-2 focus:ring-blue-500";
</script>

<form aria-label="Registrar pago" class="rounded-xl border border-slate-200 bg-slate-50 p-4" onsubmit={submit}>
  <div class="grid gap-4 sm:grid-cols-3">
    <label class={LABEL}>
      Monto (S/)
      <input bind:value={amount} class={FIELD} inputmode="decimal" placeholder="99.90" required type="text" />
    </label>
    <label class={LABEL}>
      Medio
      <select bind:value={method} class={FIELD}>
        {#each METHODS as option (option)}
          <option value={option}>{PAYMENT_METHOD_LABELS[option]}</option>
        {/each}
      </select>
    </label>
    <label class={LABEL}>
      Referencia
      <input autocomplete="off" bind:value={reference} class={FIELD} placeholder="N.º de operación" required type="text" />
    </label>
    <label class={LABEL}>
      Fecha de pago
      <input bind:value={paidOn} class={FIELD} required type="date" />
    </label>
    <label class={LABEL}>
      Cubre desde
      <input bind:value={periodStart} class={FIELD} required type="date" />
    </label>
    <label class={LABEL}>
      Cubre hasta
      <input bind:value={periodEnd} class={FIELD} min={periodStart} required type="date" />
    </label>
  </div>
  {#if errorMessage}
    <p class="mt-4 rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">{errorMessage}</p>
  {/if}
  <div class="mt-4 flex justify-end gap-3">
    <button
      class="cursor-pointer rounded-lg border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
      disabled={busy}
      onclick={onclose}
      type="button"
    >
      Cancelar
    </button>
    <button
      class="cursor-pointer rounded-lg bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700 disabled:opacity-50"
      disabled={busy}
      type="submit"
    >
      {busy ? "Guardando…" : "Guardar pago"}
    </button>
  </div>
</form>
