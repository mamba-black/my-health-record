<script lang="ts">
import {
  monthFrom,
  nextPeriodStart,
  PAYMENT_METHOD_LABELS,
  solesToCents,
  todayInLima,
} from "$entities/subscription";
import { type AdminClinic, PaymentMethod, platformApi } from "$shared/api";

let { clinic, onpaid }: { clinic: AdminClinic; onpaid: () => void } = $props();

const METHODS = [
  PaymentMethod.YAPE,
  PaymentMethod.PLIN,
  PaymentMethod.TRANSFER,
  PaymentMethod.CASH,
  PaymentMethod.OTHER,
];

let open = $state(false);
let amount = $state("");
let method = $state(PaymentMethod.YAPE);
let busy = $state(false);
let errorMessage = $state<string | null>(null);

/** Registra un mes pagado, a continuación de lo ya cubierto. */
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
    const { subscription } = await platformApi.getClinic(clinic.organizationId);
    if (!subscription) throw new Error("La clínica no tiene suscripción.");
    const periodStart = nextPeriodStart(subscription);
    await platformApi.registerPayment({
      networkId: subscription.networkId,
      amountCents,
      method,
      // No hay número de operación: la referencia solo debe ser única.
      reference: `MANUAL-${Date.now()}`,
      paidOn: todayInLima(),
      periodStart,
      periodEnd: monthFrom(periodStart),
    });
    open = false;
    onpaid();
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo marcar el pago.";
  } finally {
    busy = false;
  }
}

const FIELD = "rounded-lg border border-slate-300 bg-white px-2 py-1 text-sm";
</script>

{#if open}
  <form aria-label={`Marcar pagado: ${clinic.name}`} class="flex flex-wrap items-center gap-2" onsubmit={submit}>
    <input aria-label="Monto (S/)" bind:value={amount} class="{FIELD} w-24" inputmode="decimal" placeholder="S/" required type="text" />
    <select aria-label="Medio" bind:value={method} class={FIELD}>
      {#each METHODS as option (option)}
        <option value={option}>{PAYMENT_METHOD_LABELS[option]}</option>
      {/each}
    </select>
    <button class="cursor-pointer rounded-lg bg-blue-600 px-3 py-1 text-sm font-medium text-white disabled:opacity-50" disabled={busy} type="submit">
      {busy ? "Guardando…" : "✓ Un mes"}
    </button>
    <button class="cursor-pointer text-sm text-slate-600 underline" disabled={busy} onclick={() => (open = false)} type="button">
      Cancelar
    </button>
    {#if errorMessage}<span class="w-full text-sm text-red-700" role="alert">{errorMessage}</span>{/if}
  </form>
{:else}
  <button class="cursor-pointer text-sm font-medium text-blue-700 underline" onclick={() => (open = true)} type="button">
    Marcar pagado
  </button>
{/if}
