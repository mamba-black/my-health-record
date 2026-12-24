<script lang="ts">
import { onMount } from "svelte";
import { CLINIC_STATUS_LABELS, fieldList } from "$entities/profile";
import { formatMoment } from "$entities/subscription";
import { ClinicActions } from "$features/manage-clinic";
import { StaffPanel } from "$features/manage-staff";
import { ProofReview, SubscriptionPanel } from "$features/manage-subscription";
import { SupportPanel } from "$features/support-session";
import { type AdminClinicDetail, type ActivityTotals, platformApi } from "$shared/api";
import { ADMIN } from "$shared/config";
import { AuditHistory } from "$widgets/audit-history";

let { organizationId }: { organizationId: string } = $props();

let detail = $state<AdminClinicDetail | null>(null);
let loading = $state(false);
let errorMessage = $state<string | null>(null);

const clinic = $derived(detail?.clinic);

async function load() {
  loading = true;
  errorMessage = null;
  try {
    detail = await platformApi.getClinic(organizationId);
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo cargar la clínica.";
  } finally {
    loading = false;
  }
}

onMount(() => {
  void load();
});
</script>

<svelte:head><title>{clinic?.name ?? "Clínica"} · Administración</title></svelte:head>

{#snippet totals(title: string, activity: ActivityTotals | undefined)}
  <div>
    <dt class="text-slate-500">{title}</dt>
    <dd class="mt-0.5 tabular-nums">
      {activity?.activePractitioners ?? 0} médicos activos · {activity?.appointmentsThisMonth ?? 0} citas este mes
    </dd>
  </div>
{/snippet}

<a class="text-sm text-blue-700 hover:underline" href={ADMIN}>← Clínicas</a>

{#if errorMessage}
  <p class="mt-4 rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">{errorMessage}</p>
{/if}

{#if detail && clinic}
  <div class="mt-2 flex flex-wrap items-start justify-between gap-4">
    <div>
      <h1 class="text-2xl font-semibold">{clinic.name}</h1>
      <p class="mt-1 text-sm text-slate-600" data-testid="clinic-status">{CLINIC_STATUS_LABELS[clinic.status]}</p>
    </div>
    <div class="flex flex-wrap gap-2">
      <button
        class="cursor-pointer rounded-lg px-3 py-2 text-sm font-medium text-blue-700 hover:bg-blue-50 disabled:opacity-50"
        disabled={loading}
        onclick={load}
        type="button"
      >
        Actualizar
      </button>
      <ClinicActions canAdminister={detail.canAdminister} {clinic} onchange={(changed) => (detail = changed)} />
    </div>
  </div>

  {#if detail.suspension}
    <p class="mt-4 rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-800">
      Suspendida{detail.suspension.at ? ` el ${formatMoment(detail.suspension.at)}` : ""}.
      {#if detail.suspension.reason}Motivo: {detail.suspension.reason}{/if}
    </p>
  {/if}

  <div class="mt-6 space-y-8 rounded-xl border border-slate-200 bg-white p-5">
    <section aria-labelledby="clinic-data-title">
      <h2 class="text-lg font-semibold" id="clinic-data-title">Datos</h2>
      <dl class="mt-3 grid gap-4 text-sm sm:grid-cols-2 lg:grid-cols-3">
        <div>
          <dt class="text-slate-500">Dueño</dt>
          <dd class="mt-0.5 break-words">
            {detail.ownerName || "Sin nombre"}
            {#if detail.ownerEmail}<span class="block text-slate-600">{detail.ownerEmail}</span>{/if}
          </dd>
        </div>
        <div>
          <dt class="text-slate-500">Razón social</dt>
          <dd class="mt-0.5">{clinic.legalName ?? "—"}</dd>
        </div>
        <div>
          <dt class="text-slate-500">RUC</dt>
          <dd class="mt-0.5 tabular-nums">{clinic.taxId ?? "—"}</dd>
        </div>
        <div>
          <dt class="text-slate-500">Enlace</dt>
          <dd class="mt-0.5 break-all">{clinic.subdomain}</dd>
        </div>
        <div>
          <dt class="text-slate-500">Dominio propio</dt>
          <dd class="mt-0.5 break-all" data-testid="domain">{clinic.customDomain ?? "—"}</dd>
        </div>
        <div>
          <dt class="text-slate-500">Falta para activarla</dt>
          <dd class="mt-0.5">{detail.missingFields.length ? fieldList(detail.missingFields) : "Nada"}</dd>
        </div>
        {@render totals("Actividad de la clínica", detail.clinicActivity)}
        {@render totals("Actividad de toda la red", detail.networkActivity)}
      </dl>
    </section>

    <SupportPanel
      expiresAt={detail.supportExpiresAt}
      {organizationId}
      onopened={load}
    />

    <StaffPanel
      canAdminister={detail.canAdminister}
      onchange={(changed) => (detail = changed)}
      {organizationId}
      staff={detail.staff}
    />

    {#if detail.subscription && detail.canAdminister}
      {#if detail.canAdminister}
        <ProofReview {organizationId} onapproved={load} />
      {/if}

      <SubscriptionPanel
        {clinic}
        onchange={(subscription) => {
          if (detail) detail = { ...detail, subscription };
        }}
        subscription={detail.subscription}
      />
    {/if}

    <AuditHistory networkId={clinic.networkId} />
  </div>
{:else if loading}
  <p class="mt-6 text-sm text-slate-500">Cargando clínica…</p>
{/if}
