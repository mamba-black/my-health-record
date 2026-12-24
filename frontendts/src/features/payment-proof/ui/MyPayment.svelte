<script lang="ts">
import { clinicApi, type PaymentProofInfo, ProofStatus } from "$shared/api";

let { organizationId }: { organizationId: string } = $props();

const MAX_BYTES = 3 * 1024 * 1024;
const STATUSES: Record<number, string> = {
  [ProofStatus.PENDING]: "En revisión",
  [ProofStatus.APPROVED]: "Aprobado",
  [ProofStatus.REJECTED]: "Rechazado",
};

let open = $state(false);
let proofs = $state<PaymentProofInfo[]>([]);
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

function toggle() {
  open = !open;
  if (open) void run(() => clinicApi.listPaymentProofs(organizationId));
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

{#if open}
  <div class="order-last w-full rounded-md border border-gray-200 p-4 text-sm">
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
