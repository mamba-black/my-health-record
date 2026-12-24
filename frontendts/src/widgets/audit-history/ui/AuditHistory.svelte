<script lang="ts">
import { formatMoment } from "$entities/subscription";
import { ADMIN_PAGE_SIZE, type AuditEventInfo, platformApi } from "$shared/api";
import { changeTexts, operationText } from "../lib/describe";

/** Historial de una red. Se pide a mano porque cada consulta también queda registrada. */
let { networkId }: { networkId: string } = $props();

let events = $state<AuditEventInfo[] | null>(null);
let hasMore = $state(false);
let loading = $state(false);
let errorMessage = $state<string | null>(null);

async function load(beforeId?: string) {
  loading = true;
  errorMessage = null;
  try {
    const page = await platformApi.listNetworkEvents(networkId, beforeId);
    events = beforeId ? [...(events ?? []), ...page] : page;
    hasMore = page.length === ADMIN_PAGE_SIZE;
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo cargar el historial.";
  } finally {
    loading = false;
  }
}

const BUTTON =
  "cursor-pointer rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-50";
</script>

<section aria-labelledby="audit-title">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <h2 class="text-lg font-semibold text-slate-900" id="audit-title">Historial de la red</h2>
    <button class={BUTTON} disabled={loading} onclick={() => load()} type="button">
      {events ? "Actualizar historial" : "Ver historial"}
    </button>
  </div>
  {#if errorMessage}
    <p class="mt-3 rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">{errorMessage}</p>
  {/if}
  {#if events}
    <ol class="mt-3 divide-y divide-slate-100 text-sm">
      {#each events as event (event.id)}
        <li class="grid gap-x-4 gap-y-1 py-3 sm:grid-cols-[11rem_1fr]">
          <time class="text-slate-500 tabular-nums" datetime={new Date(Number(event.at) * 1000).toISOString()}>
            {formatMoment(event.at)}
          </time>
          <div>
            <p class="text-slate-900">
              <span class="font-medium">{operationText(event)}</span>
              <span class="text-slate-500">· {event.actorEmail ?? event.actorType}</span>
            </p>
            {#each changeTexts(event) as change (change)}
              <p class="break-words text-slate-700">{change}</p>
            {/each}
            {#if event.reason}
              <p class="break-words text-slate-600">Motivo: {event.reason}</p>
            {/if}
          </div>
        </li>
      {/each}
    </ol>
    {#if hasMore}
      <button class="{BUTTON} mt-3" disabled={loading} onclick={() => load(events?.at(-1)?.id)} type="button">
        Ver más
      </button>
    {/if}
  {/if}
</section>
