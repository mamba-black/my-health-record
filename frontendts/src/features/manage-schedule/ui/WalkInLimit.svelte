<script lang="ts">
import { onMount } from "svelte";
import { schedulingApi } from "$shared/api";
import { log } from "$shared/lib";

/**
 * Tope diario de sobrecupos del médico. Lo cambia el dueño o un administrador de la
 * clínica; el médico solo lo ve.
 */
let {
  organizationId,
  practitionerUserId,
  canEdit,
}: { organizationId: string; practitionerUserId: string; canEdit: boolean } = $props();

let limit = $state<number | null>(null);
let draft = $state(3);
let busy = $state(false);
let message = $state<string | null>(null);
let errorMessage = $state<string | null>(null);

async function save(event: Event) {
  event.preventDefault();
  busy = true;
  message = null;
  errorMessage = null;
  try {
    const schedule = await schedulingApi.setWalkInLimit(organizationId, practitionerUserId, draft);
    limit = draft = schedule.maxWalkInsPerDay;
    message = `Ahora se aceptan hasta ${limit} sobrecupos por día.`;
  } catch (error) {
    log.error("No se pudo cambiar el límite de sobrecupos", error);
    errorMessage = error instanceof Error ? error.message : "No se pudo cambiar el límite.";
  } finally {
    busy = false;
  }
}

onMount(async () => {
  try {
    limit = draft = (await schedulingApi.getSchedule(organizationId)).maxWalkInsPerDay;
  } catch (error) {
    log.warn("No se pudo leer el límite de sobrecupos", error);
  }
});
</script>

{#if limit !== null}
  <section class="mt-6 rounded-lg border border-gray-200 p-4" data-testid="walk-in-limit">
    <h2 class="text-sm font-semibold text-gray-900">Sobrecupos por día</h2>
    {#if canEdit}
      <form class="mt-2 flex flex-wrap items-center gap-3" onsubmit={save}>
        <input aria-label="Límite diario de sobrecupos" bind:value={draft} class="w-20 rounded border border-gray-300 px-2 py-1" max="50" min="0" type="number" />
        <button class="rounded-md bg-cyan-600 px-3 py-1 text-sm text-white hover:bg-cyan-700 disabled:opacity-50" disabled={busy} type="submit">
          Guardar límite
        </button>
      </form>
    {:else}
      <p class="mt-1 text-sm text-gray-600" data-limit>
        Recepción puede registrar hasta {limit} sobrecupos por día en tu agenda. Lo fija el dueño o un administrador de la clínica.
      </p>
    {/if}
    {#if message}
      <p class="mt-2 text-sm text-emerald-700" role="status">{message}</p>
    {/if}
    {#if errorMessage}
      <p class="mt-2 text-sm text-red-700" role="alert">{errorMessage}</p>
    {/if}
  </section>
{/if}
