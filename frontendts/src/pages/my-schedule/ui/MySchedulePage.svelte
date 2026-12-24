<script lang="ts">
import { onMount } from "svelte";
import { APPOINTMENT_STATUS_LABELS, formatDateTime } from "$entities/appointment";
import {
  loadProfileContext,
  practitionerClinics,
  profileContext,
  restrictionMessage,
} from "$entities/session";
import { ScheduleEditor, WalkInLimit } from "$features/manage-schedule";
import {
  AppointmentKind,
  type AppointmentInfo,
  AppointmentStatus,
  MembershipRole,
  MembershipStatus,
  schedulingApi,
} from "$shared/api";
import { CLINIC_PUBLIC_PREFIX } from "$shared/config";
import { log } from "$shared/lib";

let selected = $state<string | null>(null);
let appointments = $state<AppointmentInfo[]>([]);
let busy = $state(false);
let message = $state<string | null>(null);
let errorMessage = $state<string | null>(null);

const clinic = $derived($practitionerClinics.find((m) => m.organizationId === selected));
/** Dueño o administrador de la clínica: fija el tope de sobrecupos. */
const canConfigure = $derived(
  ($profileContext?.memberships ?? []).some(
    (m) =>
      m.organizationId === selected &&
      m.status === MembershipStatus.ACTIVE &&
      [MembershipRole.OWNER, MembershipRole.ADMIN].includes(m.role),
  ),
);
/** Solo sus propios sobrecupos: si además es dueño, la lista trae a otros médicos. */
const canReject = (a: AppointmentInfo) =>
  a.kind === AppointmentKind.WALK_IN &&
  a.status === AppointmentStatus.ARRIVED &&
  a.practitionerUserId === clinic?.userId;

async function load(organizationId: string) {
  // Desde la medianoche: los sobrecupos de hoy empiezan cuando el paciente llega.
  const from = new Date();
  from.setHours(0, 0, 0, 0);
  const to = new Date(from.getTime() + 8 * 24 * 60 * 60 * 1000);
  try {
    appointments = await schedulingApi.clinicAppointments(organizationId, from, to);
  } catch (error) {
    log.warn("No se pudo leer la agenda", error);
  }
}

async function reject(a: AppointmentInfo) {
  busy = true;
  message = null;
  errorMessage = null;
  try {
    await schedulingApi.rejectWalkIn(a.id);
    message = `Rechazaste el sobrecupo de ${a.patientName ?? "el paciente"}.`;
    await load(a.organizationId);
  } catch (error) {
    log.error("No se pudo rechazar el sobrecupo", error);
    errorMessage = error instanceof Error ? error.message : "No se pudo rechazar el sobrecupo.";
  } finally {
    busy = false;
  }
}

$effect(() => {
  if (!selected && $practitionerClinics.length > 0) selected = $practitionerClinics[0].organizationId;
});

$effect(() => {
  const organizationId = selected;
  if (organizationId) void load(organizationId);
});

onMount(() => {
  void loadProfileContext();
});
</script>

<div class="max-w-3xl mx-auto">
  <h1 class="text-2xl font-semibold text-gray-900">Mi agenda</h1>
  {#if $practitionerClinics.length === 0}
    <p class="mt-4 text-sm text-gray-500">Necesitas una membresía de médico activa en una clínica activa.</p>
  {:else}
    {#if $practitionerClinics.length > 1}
      <select bind:value={selected} class="mt-3 rounded-md border border-gray-300 px-2 py-1" aria-label="Clínica">
        {#each $practitionerClinics as m (m.organizationId)}
          <option value={m.organizationId}>{m.organizationName}</option>
        {/each}
      </select>
    {/if}
    {#if clinic}
      <p class="mt-2 text-sm text-gray-600">
        {clinic.organizationName} · enlace público:
        <a class="underline" href="{CLINIC_PUBLIC_PREFIX}{clinic.organizationSubdomain}">/c/{clinic.organizationSubdomain}</a>
      </p>
      {#if restrictionMessage(clinic)}
        <p class="mt-3 p-3 rounded-md bg-amber-50 text-sm text-amber-900" role="status">{restrictionMessage(clinic)}</p>
      {:else}
        {#key clinic.organizationId}
          <ScheduleEditor organizationId={clinic.organizationId} />
          <WalkInLimit canEdit={canConfigure} organizationId={clinic.organizationId} practitionerUserId={clinic.userId} />
        {/key}
      {/if}

      <h2 class="mt-8 text-lg font-semibold text-gray-900">Mis citas de los próximos días</h2>
      {#if message}
        <p class="mt-2 text-sm text-emerald-700" role="status">{message}</p>
      {/if}
      {#if errorMessage}
        <p class="mt-2 text-sm text-red-700" role="alert">{errorMessage}</p>
      {/if}
      {#if appointments.length === 0}
        <p class="text-sm text-gray-500">No tienes citas reservadas.</p>
      {:else}
        <ul class="mt-2 divide-y divide-gray-100">
          {#each appointments as a (a.id)}
            <li
              class="py-2 flex flex-wrap items-center justify-between gap-2 text-sm {a.status === AppointmentStatus.REJECTED ? 'text-gray-400 line-through' : 'text-gray-800'}"
              data-appointment={a.id}
            >
              <span>
                <span class="capitalize">{formatDateTime(a.start)}</span> · {a.patientName ?? "Paciente"} ·
                <span class="text-gray-500" data-status>{APPOINTMENT_STATUS_LABELS[a.status]}</span>
                {#if a.kind === AppointmentKind.WALK_IN}
                  <span class="ml-1 rounded bg-amber-100 px-1.5 py-0.5 text-xs font-medium text-amber-800 no-underline">Sobrecupo</span>
                {/if}
              </span>
              {#if canReject(a)}
                <button class="rounded-md border border-red-300 px-3 py-1 text-red-700 disabled:opacity-50" disabled={busy} onclick={() => reject(a)} type="button">
                  Rechazar
                </button>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  {/if}
</div>
