<script lang="ts">
import { onMount } from "svelte";
import {
  DEFAULT_TIMEZONE,
  formatDateTime,
  isUpcoming,
} from "$entities/appointment";
import { authStore } from "$entities/session";
import {
  type AppointmentInfo,
  AppointmentStatus,
  schedulingApi,
} from "$shared/api";
import { COMPLETE_PROFILE, MY_APPOINTMENTS } from "$shared/config";
import { log } from "$shared/lib";

let upcomingAppointments = $state<AppointmentInfo[]>([]);
let loadingAppointments = $state(true);
let qrDialog = $state<HTMLDialogElement | undefined>(undefined);

async function loadUpcomingAppointments() {
  loadingAppointments = true;
  try {
    const all = await schedulingApi.myAppointments();
    upcomingAppointments = all
      .filter(
        (a) => a.status === AppointmentStatus.BOOKED && isUpcoming(a.start),
      )
      .sort((a, b) => a.start.localeCompare(b.start))
      .slice(0, 3);
  } catch (error) {
    log.warn("No se pudieron cargar las próximas citas del portal", error);
    upcomingAppointments = [];
  } finally {
    loadingAppointments = false;
  }
}

function openQrModal() {
  qrDialog?.showModal();
}

function closeQrModal() {
  qrDialog?.close();
}

function handleQrBackdropClick(event: MouseEvent) {
  if (event.target === qrDialog) {
    closeQrModal();
  }
}

onMount(loadUpcomingAppointments);
</script>

<div class="space-y-5">
  <!-- Cabecera del Portal Paciente -->
  <div class="flex flex-wrap items-center justify-between gap-3 pb-4 border-b border-slate-200/80">
    <div>
      <h1 class="text-xl sm:text-2xl font-bold text-slate-900">
        Mi Historial Clínico - {$authStore.user ?? "Paciente"}
      </h1>
      <p class="text-xs sm:text-sm text-slate-500 mt-0.5">
        Resumen personal sincronizado bajo estándar HL7 FHIR R4
      </p>
    </div>
    <div class="flex items-center gap-2">
      <a
        href={MY_APPOINTMENTS}
        class="px-3.5 py-2 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs sm:text-sm font-semibold shadow-2xs transition-colors"
      >
        Ver mis citas
      </a>
      <a
        href={COMPLETE_PROFILE}
        class="px-3.5 py-2 rounded-xl bg-white hover:bg-slate-50 text-slate-700 border border-slate-200 text-xs sm:text-sm font-semibold transition-colors"
      >
        Mi perfil
      </a>
    </div>
  </div>

  <!-- Fila 1: Recetas Activas + Próximas Citas + QR Emergencia -->
  <div class="grid grid-cols-1 lg:grid-cols-12 gap-4">
    <!-- Mis Recetas Activas (5 cols) -->
    <section class="lg:col-span-5 bg-white p-5 rounded-2xl border border-slate-200/80 shadow-2xs flex flex-col justify-between">
      <div>
        <div class="flex items-center justify-between mb-3">
          <h2 class="text-sm font-bold text-slate-800">Mis Recetas Activas</h2>
          <span class="text-xs font-medium text-blue-600 bg-blue-50 px-2 py-0.5 rounded-md">
            0 activas
          </span>
        </div>
        <div class="rounded-xl bg-slate-50 border border-dashed border-slate-200 p-5 text-center">
          <p class="text-sm font-medium text-slate-700">Sin recetas activas registradas</p>
          <p class="text-xs text-slate-500 mt-1">
            Tus prescripciones médicas aparecerán aquí automáticamente tras cada atención.
          </p>
        </div>
      </div>
      <div class="mt-4 pt-3 border-t border-slate-100 text-xs text-slate-400 flex items-center justify-between">
        <span>Farmacia clínica</span>
        <span class="font-mono text-slate-500">FHIR MedicationRequest</span>
      </div>
    </section>

    <!-- Próximas Citas (4 cols) - Datos reales -->
    <section class="lg:col-span-4 bg-white p-5 rounded-2xl border border-slate-200/80 shadow-2xs flex flex-col justify-between">
      <div>
        <div class="flex items-center justify-between mb-3">
          <h2 class="text-sm font-bold text-slate-800">Próximas Citas</h2>
          <a href={MY_APPOINTMENTS} class="text-xs font-medium text-blue-600 hover:text-blue-700">
            Ver todas →
          </a>
        </div>

        {#if loadingAppointments}
          <p class="text-xs text-slate-500 py-4">Cargando tus citas...</p>
        {:else if upcomingAppointments.length === 0}
          <div class="rounded-xl bg-slate-50 border border-dashed border-slate-200 p-4 text-center">
            <p class="text-sm font-medium text-slate-700">No tienes citas próximas</p>
            <p class="text-xs text-slate-500 mt-1">
              Cuando reserves una consulta con una clínica, aparecerá aquí.
            </p>
          </div>
        {:else}
          <div class="space-y-3">
            {#each upcomingAppointments as appt, i (appt.id)}
              <div class={`border-l-2 pl-3 ${i === 0 ? "border-blue-600" : "border-sky-400"}`}>
                <p class="text-sm font-semibold text-slate-800">{appt.clinicName}</p>
                <p class="text-xs text-slate-500">{formatDateTime(appt.start, DEFAULT_TIMEZONE)}</p>
                <p class="text-xs text-blue-600 font-medium">{appt.practitionerName}</p>
              </div>
            {/each}
          </div>
        {/if}
      </div>

      <div class="mt-4 pt-3 border-t border-slate-100 text-xs text-slate-400 flex items-center justify-between">
        <span>Sincronizado</span>
        <span class="font-mono text-emerald-600">HL7 FHIR</span>
      </div>
    </section>

    <!-- QR Emergencia IPS (3 cols) -->
    <button
      type="button"
      onclick={openQrModal}
      class="lg:col-span-3 bg-white p-5 rounded-2xl border border-slate-200/80 shadow-2xs flex flex-col items-center justify-center text-center hover:border-blue-400 transition-colors group cursor-pointer"
      title="Haz clic para ampliar el QR de emergencia"
    >
      <span class="text-sm font-bold text-slate-800 leading-tight mb-3">QR Emergencia (IPS)</span>
      <div class="p-2.5 bg-slate-50 rounded-xl border border-slate-200 group-hover:scale-105 transition-transform">
        <svg class="w-24 h-24 text-slate-900" viewBox="0 0 36 36" fill="currentColor">
          <path d="M2 2h10v10H2V2zm2 2v6h6V4H4zm2 2h2v2H6V6zm18-4h10v10H24V2zm2 2v6h6V4h-6zm2 2h2v2h-2V6zM2 24h10v10H2V24zm2 2v6h6v-6H4zm2 2h2v2H6v-2zm10-26h2v4h-2V2zm4 2h2v2h-2V4zm-4 4h4v2h-4V8zm-2 6h2v4h-2v-4zm4 0h4v2h-4v-2zm6 0h2v4h-2v-4zm4 2h4v2h-4v-2zM2 16h6v2H2v-2zm8 2h4v4h-4v-4zm6 0h2v6h-2v-6zm4 2h4v2h-4v-2zm6 0h2v4h-2v-4zm4 2h4v2h-4v-2zM14 26h4v2h-4v-2zm6 2h2v6h-2v-6zm4 0h4v2h-4v-2zm6 2h4v4h-4v-4zm-14 2h2v2h-2v-2z" />
        </svg>
      </div>
      <span class="mt-3 text-xs font-semibold text-blue-600">Acceso rápido HL7 FHIR</span>
    </button>
  </div>

  <!-- Fila 2: Resultados de Laboratorio + Mis Signos Vitales -->
  <div class="grid grid-cols-1 lg:grid-cols-12 gap-4">
    <!-- Resultados de Laboratorio (6 cols) -->
    <section class="lg:col-span-6 bg-white p-5 rounded-2xl border border-slate-200/80 shadow-2xs">
      <div class="flex items-center justify-between mb-3">
        <h2 class="text-sm font-bold text-slate-800">Resultados de Laboratorio</h2>
        <span class="text-xs text-slate-400 font-mono">DiagnosticReport</span>
      </div>
      <div class="rounded-xl bg-slate-50 border border-dashed border-slate-200 p-5 text-center">
        <p class="text-sm font-medium text-slate-700">No hay resultados publicados todavía</p>
        <p class="text-xs text-slate-500 mt-1">
          Aquí podrás descargar tus informes de laboratorio e imágenes en PDF.
        </p>
      </div>
    </section>

    <!-- Mis Signos Vitales (6 cols) -->
    <section class="lg:col-span-6 bg-white p-5 rounded-2xl border border-slate-200/80 shadow-2xs">
      <div class="flex items-center justify-between mb-3">
        <h2 class="text-sm font-bold text-slate-800">Mis Signos Vitales</h2>
        <span class="text-xs text-slate-400 font-mono">Observation</span>
      </div>
      <div class="grid grid-cols-3 gap-3">
        <div class="rounded-xl bg-blue-50/70 border border-blue-100 p-3.5 text-center">
          <p class="text-xs font-medium text-slate-600">Presión Art.</p>
          <p class="text-lg font-bold text-slate-900 mt-1">--/--</p>
          <p class="text-[11px] font-medium text-blue-600">mmHg</p>
        </div>
        <div class="rounded-xl bg-rose-50/70 border border-rose-100 p-3.5 text-center">
          <p class="text-xs font-medium text-slate-600">Frec. Card.</p>
          <p class="text-lg font-bold text-slate-900 mt-1">--</p>
          <p class="text-[11px] font-medium text-rose-600">lpm</p>
        </div>
        <div class="rounded-xl bg-emerald-50/70 border border-emerald-100 p-3.5 text-center">
          <p class="text-xs font-medium text-slate-600">Glucosa</p>
          <p class="text-lg font-bold text-slate-900 mt-1">--</p>
          <p class="text-[11px] font-medium text-emerald-600">mg/dL</p>
        </div>
      </div>
    </section>
  </div>
</div>

<!-- Modal QR de Emergencia IPS -->
<dialog
  bind:this={qrDialog}
  onclick={handleQrBackdropClick}
  class="m-auto rounded-2xl p-6 max-w-sm w-[calc(100%-2rem)] bg-white shadow-2xl border border-slate-200 backdrop:bg-slate-900/50"
>
  <div class="flex items-center justify-between mb-4">
    <h3 class="text-base font-bold text-slate-900">QR de Emergencia (IPS)</h3>
    <button
      type="button"
      onclick={closeQrModal}
      class="text-slate-400 hover:text-slate-600 text-sm font-semibold cursor-pointer"
    >
      Cerrar
    </button>
  </div>
  <div class="flex flex-col items-center text-center space-y-3">
    <div class="p-4 bg-slate-50 rounded-2xl border border-slate-200">
      <svg class="w-44 h-44 text-slate-900" viewBox="0 0 36 36" fill="currentColor">
        <path d="M2 2h10v10H2V2zm2 2v6h6V4H4zm2 2h2v2H6V6zm18-4h10v10H24V2zm2 2v6h6V4h-6zm2 2h2v2h-2V6zM2 24h10v10H2V24zm2 2v6h6v-6H4zm2 2h2v2H6v-2zm10-26h2v4h-2V2zm4 2h2v2h-2V4zm-4 4h4v2h-4V8zm-2 6h2v4h-2v-4zm4 0h4v2h-4v-2zm6 0h2v4h-2v-4zm4 2h4v2h-4v-2zM2 16h6v2H2v-2zm8 2h4v4h-4v-4zm6 0h2v6h-2v-6zm4 2h4v2h-4v-2zm6 0h2v4h-2v-4zm4 2h4v2h-4v-2zM14 26h4v2h-4v-2zm6 2h2v6h-2v-6zm4 0h4v2h-4v-2zm6 2h4v4h-4v-4zm-14 2h2v2h-2v-2z" />
      </svg>
    </div>
    <p class="text-xs text-slate-600">
      International Patient Summary (HL7 FHIR). Permite al personal de emergencias consultar alergias y datos críticos.
    </p>
  </div>
</dialog>
