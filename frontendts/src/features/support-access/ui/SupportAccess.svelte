<script lang="ts">
import { onMount } from "svelte";
import { clinicApi } from "$shared/api";
import { log } from "$shared/lib";

let { organizationId }: { organizationId: string } = $props();

let open = $state(false);
/** Segundos Unix; sin valor, no hay acceso abierto. */
let expiresAt = $state<string | undefined>(undefined);
let hours = $state(1);
let reason = $state("");
let busy = $state(false);
let errorMessage = $state<string | null>(null);

const until = $derived(
  expiresAt
    ? new Intl.DateTimeFormat("es-PE", { dateStyle: "short", timeStyle: "short" }).format(
        Number(expiresAt) * 1000,
      )
    : null,
);

async function run(action: () => Promise<{ expiresAt?: string }>) {
  busy = true;
  errorMessage = null;
  try {
    expiresAt = (await action()).expiresAt;
  } catch (error) {
    log.error("No se pudo cambiar el acceso de soporte", error);
    errorMessage = error instanceof Error ? error.message : "No se pudo completar la acción.";
  } finally {
    busy = false;
  }
}

onMount(() => {
  void run(() => clinicApi.getSupportAccess(organizationId));
});
</script>

<button
  class="rounded-md border border-gray-300 px-4 py-2 text-sm font-medium text-gray-700 hover:bg-gray-50"
  onclick={() => (open = !open)}
  type="button"
>
  {until ? "Soporte con acceso" : "Dar acceso a soporte"}
</button>

{#if open}
  <div class="order-last w-full rounded-md border border-gray-200 p-4 text-sm">
    <p class="text-gray-600">
      Soporte verá tus horarios y las horas de las citas, sin datos de pacientes, y no podrá cambiar nada.
    </p>
    {#if until}
      <p class="mt-2 font-medium text-gray-900">Acceso abierto hasta {until}.</p>
      <button
        class="mt-3 rounded-md border border-red-300 px-4 py-2 font-medium text-red-700 hover:bg-red-50 disabled:opacity-50"
        disabled={busy}
        onclick={() => run(() => clinicApi.revokeSupportAccess(organizationId))}
        type="button"
      >
        Quitar acceso
      </button>
    {:else}
      <form
        class="mt-3 flex flex-wrap items-end gap-3"
        onsubmit={(event) => {
          event.preventDefault();
          void run(() => clinicApi.grantSupportAccess(organizationId, hours, reason));
        }}
      >
        <label class="font-medium text-gray-700">
          Duración
          <select bind:value={hours} class="mt-1 block rounded-md border border-gray-300 px-3 py-2 font-normal">
            <option value={1}>1 hora</option>
            <option value={24}>1 día</option>
          </select>
        </label>
        <label class="min-w-48 flex-1 font-medium text-gray-700">
          Motivo
          <input bind:value={reason} class="mt-1 block w-full rounded-md border border-gray-300 px-3 py-2 font-normal" required type="text" />
        </label>
        <button
          class="rounded-md bg-cyan-600 px-4 py-2 font-medium text-white hover:bg-cyan-700 disabled:opacity-50"
          disabled={busy || !reason.trim()}
          type="submit"
        >
          Dar acceso
        </button>
      </form>
    {/if}
    {#if errorMessage}
      <p class="mt-3 text-red-700" role="alert">{errorMessage}</p>
    {/if}
  </div>
{/if}
