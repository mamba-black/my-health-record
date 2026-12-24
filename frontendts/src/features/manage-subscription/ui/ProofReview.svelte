<script lang="ts">
import { onMount } from "svelte";
import { formatMoment, PAYMENT_METHOD_LABELS, solesToCents } from "$entities/subscription";
import { PaymentMethod, type PaymentProofInfo, platformApi, ProofStatus } from "$shared/api";
import { ReasonDialog } from "$shared/ui";

let { organizationId, onapproved }: { organizationId: string; onapproved: () => void } = $props();

const METHODS = [
  PaymentMethod.YAPE,
  PaymentMethod.PLIN,
  PaymentMethod.TRANSFER,
  PaymentMethod.CASH,
  PaymentMethod.OTHER,
];

let proofs = $state<PaymentProofInfo[]>([]);
let amount = $state("");
let method = $state(PaymentMethod.YAPE);
let rejecting = $state<PaymentProofInfo | null>(null);
let busy = $state(false);
let errorMessage = $state<string | null>(null);

const pending = $derived(proofs.filter((proof) => proof.status === ProofStatus.PENDING));

async function run(action: () => Promise<void>) {
  busy = true;
  errorMessage = null;
  try {
    await action();
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo completar la acción.";
  } finally {
    busy = false;
  }
}

/** Abre el archivo en otra pestaña. El tipo lo fija el servidor: PDF, PNG o JPG. */
const view = (proof: PaymentProofInfo) =>
  run(async () => {
    const file = await platformApi.getPaymentProofFile(organizationId, proof.id);
    const blob = new Blob([new Uint8Array(file.content)], { type: file.contentType });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.target = "_blank";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
  });

const approve = (proof: PaymentProofInfo) =>
  run(async () => {
    const amountCents = solesToCents(amount);
    if (!amountCents) throw new Error("Escribe el monto en soles, como 99.90.");
    proofs = (
      await platformApi.approvePaymentProof({ organizationId, proofId: proof.id, amountCents, method })
    ).proofs;
    amount = "";
    onapproved();
  });

onMount(() => {
  void run(async () => {
    proofs = (await platformApi.listPaymentProofs(organizationId)).proofs;
  });
});

const FIELD = "rounded-lg border border-slate-300 bg-white px-2 py-1 text-sm";
const BUTTON = "cursor-pointer rounded-lg border px-3 py-1 text-sm font-medium disabled:opacity-50";
</script>

<section aria-labelledby="proofs-title">
  <h2 class="text-lg font-semibold" id="proofs-title">Comprobantes por revisar</h2>
  {#if errorMessage}<p class="mt-2 text-sm text-red-700" role="alert">{errorMessage}</p>{/if}
  <ul class="mt-2 divide-y divide-slate-100 text-sm">
    {#each pending as proof (proof.id)}
      <li class="flex flex-wrap items-center gap-2 py-2">
        <span class="mr-auto break-all">{formatMoment(proof.createdAt)} · {proof.fileName}</span>
        <button class="{BUTTON} border-slate-300 text-slate-700" disabled={busy} onclick={() => view(proof)} type="button">Ver</button>
        <input aria-label="Monto (S/)" bind:value={amount} class="{FIELD} w-24" inputmode="decimal" placeholder="S/" type="text" />
        <select aria-label="Medio" bind:value={method} class={FIELD}>
          {#each METHODS as option (option)}
            <option value={option}>{PAYMENT_METHOD_LABELS[option]}</option>
          {/each}
        </select>
        <button class="{BUTTON} border-blue-600 bg-blue-600 text-white" disabled={busy || !amount} onclick={() => approve(proof)} type="button">
          ✓ Aprobar un mes
        </button>
        <button class="{BUTTON} border-red-300 text-red-700" disabled={busy} onclick={() => (rejecting = proof)} type="button">Rechazar</button>
      </li>
    {:else}
      <li class="py-2 text-slate-500">No hay comprobantes pendientes.</li>
    {/each}
  </ul>
</section>

{#if rejecting}
  {@const proof = rejecting}
  <ReasonDialog
    confirmLabel="Rechazar comprobante"
    danger
    description="La clínica verá el motivo."
    onclose={() => (rejecting = null)}
    onconfirm={async (reason) => {
      proofs = (await platformApi.rejectPaymentProof(organizationId, proof.id, reason)).proofs;
    }}
    title={proof.fileName}
  />
{/if}
