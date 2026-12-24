<script lang="ts">
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { CLINIC_STATUS_LABELS } from "$entities/profile";
import { PLAN_LABELS, STAGE_LABELS, STAGE_STYLES } from "$entities/subscription";
import { ADMIN_PAGE_SIZE, type AdminClinic, ClinicStatus, platformApi, SubscriptionPlan } from "$shared/api";
import { adminClinicPath } from "$shared/config";
import { CreateClinic } from "$features/manage-clinic";
import { MarkPaidButton, PlanLimits } from "$features/manage-subscription";

let text = $state(page.url.searchParams.get("q") ?? "");
/** Texto de la búsqueda que se está mostrando: «Ver más» continúa esa, no la escrita. */
let searched = $state("");
let clinics = $state<AdminClinic[] | null>(null);
let hasMore = $state(false);
let loading = $state(false);
let errorMessage = $state<string | null>(null);

async function load(query: string, beforeId?: string) {
  loading = true;
  errorMessage = null;
  try {
    const found = await platformApi.searchClinics(query, beforeId);
    clinics = beforeId ? [...(clinics ?? []), ...found] : found;
    searched = query;
    hasMore = found.length === ADMIN_PAGE_SIZE;
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudieron cargar las clínicas.";
  } finally {
    loading = false;
  }
}

function search(event: SubmitEvent) {
  event.preventDefault();
  if (loading) return;
  const query = text.trim();
  // La búsqueda queda en la dirección para volver a ella desde el detalle.
  const url = new URL(page.url);
  if (query) url.searchParams.set("q", query);
  else url.searchParams.delete("q");
  void goto(url, { replaceState: true, keepFocus: true, noScroll: true });
  void load(query);
}

onMount(() => {
  void load(text.trim());
});
</script>

<svelte:head><title>Clínicas · Administración</title></svelte:head>

<h1 class="text-2xl font-semibold">Clínicas</h1>
<div class="mt-3 flex flex-wrap items-start gap-3">
  <CreateClinic oncreated={() => load(searched)} />
  <PlanLimits />
</div>
<form class="mt-4 flex gap-2" onsubmit={search} role="search">
  <input
    aria-label="Buscar clínica"
    bind:value={text}
    class="w-full max-w-md rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
    placeholder="Nombre, enlace, dominio o RUC completo"
    type="search"
  />
  <button
    class="cursor-pointer rounded-lg bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700 disabled:opacity-50"
    disabled={loading}
    type="submit"
  >
    Buscar
  </button>
</form>

{#if errorMessage}
  <p class="mt-4 rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">{errorMessage}</p>
{/if}

{#if clinics === null}
  {#if loading}<p class="mt-6 text-sm text-slate-500">Cargando clínicas…</p>{/if}
{:else if clinics.length === 0}
  <p class="mt-6 text-sm text-slate-600">
    {searched ? `Ninguna clínica coincide con «${searched}».` : "Aún no hay clínicas."}
  </p>
{:else}
  <div class="mt-4 overflow-x-auto rounded-xl border border-slate-200 bg-white" aria-busy={loading}>
    <table class="w-full min-w-176 text-left text-sm">
      <thead class="border-b border-slate-200 text-slate-500">
        <tr>
          <th class="px-4 py-3 font-medium">Clínica</th>
          <th class="px-4 py-3 font-medium">RUC</th>
          <th class="px-4 py-3 font-medium">Estado</th>
          <th class="px-4 py-3 font-medium">Plan</th>
          <th class="px-4 py-3 font-medium">Etapa</th>
          <th class="px-4 py-3 font-medium">Pago</th>
        </tr>
      </thead>
      <tbody class="divide-y divide-slate-100">
        {#each clinics as clinic (clinic.organizationId)}
          <tr class="hover:bg-slate-50">
            <td class="px-4 py-3">
              <a class="font-medium text-blue-700 hover:underline" href={adminClinicPath(clinic.organizationId)}>
                {clinic.name}
              </a>
              <span class="block text-slate-500">{clinic.customDomain ?? clinic.subdomain}</span>
            </td>
            <td class="px-4 py-3 tabular-nums">{clinic.taxId ?? "—"}</td>
            <td class="px-4 py-3 {clinic.status === ClinicStatus.SUSPENDED ? 'font-medium text-red-700' : ''}">
              {CLINIC_STATUS_LABELS[clinic.status]}
            </td>
            <td class="px-4 py-3">{PLAN_LABELS[clinic.plan]}</td>
            <td class="px-4 py-3">
              <span class="rounded-md px-2 py-0.5 font-medium whitespace-nowrap {STAGE_STYLES[clinic.stage]}">
                {STAGE_LABELS[clinic.stage]}
              </span>
            </td>
            <td class="px-4 py-3">
              {#if clinic.plan === SubscriptionPlan.FREE}
                <span class="text-slate-500">Gratis</span>
              {:else if clinic.paid}
                <span class="font-medium text-emerald-700">✓ Pagado</span>
              {:else}
                <span class="mr-2 font-medium text-red-700">No pagado</span>
                <MarkPaidButton {clinic} onpaid={() => load(searched)} />
              {/if}
              {#if clinic.proofPending}
                <a class="block font-medium text-amber-700 underline" href={adminClinicPath(clinic.organizationId)}>
                  Comprobante por revisar
                </a>
              {/if}
              {#if clinic.planRequestPending}
                <a class="block font-medium text-amber-700 underline" href={adminClinicPath(clinic.organizationId)}>
                  Pide cambiar de plan
                </a>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  {#if hasMore}
    <button
      class="mt-4 cursor-pointer rounded-lg border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-50"
      disabled={loading}
      onclick={() => load(searched, clinics?.at(-1)?.organizationId)}
      type="button"
    >
      Ver más
    </button>
  {/if}
{/if}
