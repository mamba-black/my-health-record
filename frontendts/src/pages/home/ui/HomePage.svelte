<script lang="ts">
import { goto } from "$app/navigation";
import {
  agendaClinics,
  authStore,
  canSearchPatients,
  showsClinics,
} from "$entities/session";
import { LoginForm } from "$features/auth";
import {
  CLINIC_AGENDA,
  MY_APPOINTMENTS,
  MY_CLINICS,
  PORTAL,
  SEARCH,
} from "$shared/config";

type PortalRole = "patient" | "clinic";

let currentRole = $state<PortalRole>("patient");
let modalRole = $state<PortalRole>("patient");
let toastMessage = $state("");
let toastVisible = $state(false);
let toastTimer: ReturnType<typeof setTimeout> | undefined;
let qrDialog = $state<HTMLDialogElement | undefined>(undefined);
let loginDialog = $state<HTMLDialogElement | undefined>(undefined);

const roleHint = $derived(
  currentRole === "patient"
    ? "Vista destacada: Expediente personal, recetas activas y código QR de emergencia IPS."
    : "Vista destacada: Consola clínica multi-tenant, atención de pacientes y auditoría HL7 FHIR.",
);

function selectRole(role: PortalRole) {
  currentRole = role;
}

function showToast(message: string) {
  toastMessage = message;
  toastVisible = true;
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toastVisible = false;
  }, 3000);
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

function openLoginModal(role: PortalRole) {
  modalRole = role;
  loginDialog?.showModal();
}

function closeLoginModal() {
  loginDialog?.close();
}

function handleLoginBackdropClick(event: MouseEvent) {
  if (event.target === loginDialog) {
    closeLoginModal();
  }
}

function handlePortalAccess(role: PortalRole) {
  if (!$authStore.isAuthenticated) {
    openLoginModal(role);
    return;
  }

  if (role === "patient") {
    goto(PORTAL);
    return;
  }

  if ($agendaClinics.length > 0) {
    goto(CLINIC_AGENDA);
  } else if ($showsClinics) {
    goto(MY_CLINICS);
  } else if ($canSearchPatients) {
    goto(SEARCH);
  } else {
    goto(MY_APPOINTMENTS);
  }
}
</script>

<div class="min-h-[calc(100vh-5rem)] bg-[#F8FAFC] text-slate-900 antialiased selection:bg-blue-100 selection:text-blue-900">
  <!-- =====================================================================
       HERO SECTION & SELECTOR DE AUDIENCIA INTERACTIVO
       ===================================================================== -->
  <main id="inicio" class="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 pt-10 pb-20 sm:pt-14">
    <div class="text-center max-w-3xl mx-auto">
      <!-- Badge técnico sutil -->
      <div class="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-white border border-slate-200 text-xs font-medium text-slate-600 shadow-2xs mb-5">
        <span class="w-2 h-2 rounded-full bg-emerald-500"></span>
        Ecosistema Clínico Interoperable · Estándar HL7 FHIR R4
      </div>

      <!-- Titular Principal -->
      <h1 class="text-3xl sm:text-5xl font-extrabold tracking-tight text-slate-900 leading-[1.15]">
        Una plataforma. Dos portales. Cuidado unificado.
      </h1>

      <!-- Subtítulo -->
      <p class="mt-4 text-base sm:text-lg text-slate-600 leading-relaxed max-w-2xl mx-auto">
        ClickCare conecta a pacientes y proveedores de salud en un ecosistema clínico interoperable con estándar HL7 FHIR.
      </p>

      <!-- Selector de Perfil Interactivo -->
      <div class="mt-8 flex flex-col items-center">
        <div
          class="inline-flex p-1.5 rounded-2xl bg-slate-200/75 border border-slate-200/90 shadow-inner"
          role="tablist"
          aria-label="Selector de Portal"
        >
          <button
            type="button"
            role="tab"
            aria-selected={currentRole === "patient"}
            onclick={() => selectRole("patient")}
            class="px-5 sm:px-7 py-2.5 rounded-xl text-sm font-semibold transition-all duration-200 flex items-center gap-2 cursor-pointer {currentRole === 'patient'
              ? 'bg-white text-blue-600 shadow-sm'
              : 'text-slate-600 hover:text-slate-900'}"
          >
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
              <path stroke-linecap="round" stroke-linejoin="round" d="M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z" />
            </svg>
            Soy Paciente
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={currentRole === "clinic"}
            onclick={() => selectRole("clinic")}
            class="px-5 sm:px-7 py-2.5 rounded-xl text-sm font-semibold transition-all duration-200 flex items-center gap-2 cursor-pointer {currentRole === 'clinic'
              ? 'bg-white text-indigo-600 shadow-sm'
              : 'text-slate-600 hover:text-slate-900'}"
          >
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
              <path stroke-linecap="round" stroke-linejoin="round" d="M19 21V5a2 2 0 00-2-2H7a2 2 0 00-2 2v16m14 0h2m-2 0h-5m-9 0H3m2 0h5M9 7h1m-1 4h1m4-4h1m-1 4h1m-5 10v-5a1 1 0 011-1h2a1 1 0 011 1v5m-4 0h4" />
            </svg>
            Soy Clínica / Médico
          </button>
        </div>

        <p class="mt-3 text-xs font-medium transition-colors {currentRole === 'patient' ? 'text-blue-600' : 'text-indigo-600'}">
          {roleHint}
        </p>
      </div>
    </div>

    <!-- =====================================================================
         CONTENEDOR DUAL DE VISTAS PREVIAS DE PORTAL
         ===================================================================== -->
    <section id="portales" class="mt-10 grid grid-cols-1 lg:grid-cols-2 gap-8 items-stretch">
      <!-- TARJETA IZQUIERDA: PORTAL PACIENTE -->
      <div class="flex flex-col">
        <div class="flex items-center justify-between mb-3 px-1">
          <h2 class="text-base font-bold text-blue-600 flex items-center gap-2">
            <span class="w-2.5 h-2.5 rounded-full bg-blue-600"></span>
            Portal Paciente
          </h2>
          <span
            class="text-[11px] font-semibold px-2.5 py-0.5 rounded-full bg-blue-100 text-blue-700 transition-opacity {currentRole === 'patient'
              ? 'opacity-100'
              : 'opacity-0'}"
          >
            Seleccionado
          </span>
        </div>

        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          onclick={() => selectRole("patient")}
          class="portal-card flex-1 bg-white rounded-2xl border border-slate-200 overflow-hidden flex flex-col cursor-pointer {currentRole === 'patient'
            ? 'portal-active-patient'
            : 'portal-dimmed'}"
        >
          <!-- Barra superior -->
          <div class="bg-blue-600 px-4 py-2.5 flex items-center justify-between text-white">
            <div class="flex items-center gap-2">
              <div class="w-6 h-6 rounded-lg bg-white/20 flex items-center justify-center">
                <svg class="w-3.5 h-3.5 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5">
                  <path d="M12 5v14M5 12h14" />
                </svg>
              </div>
              <span class="text-xs font-bold tracking-tight">ClickCare · Personal Health</span>
            </div>
            <div class="flex items-center gap-2.5">
              <span class="text-[10px] bg-blue-700/80 px-2 py-0.5 rounded font-mono">FHIR ID: #PAT-9042</span>
              <div class="w-6 h-6 rounded-full bg-blue-100 text-blue-800 text-[10px] font-bold flex items-center justify-center">
                ER
              </div>
            </div>
          </div>

          <!-- Cuerpo simulado -->
          <div class="flex flex-1 bg-slate-50/70">
            <!-- Mini Sidebar Azul -->
            <div class="w-11 bg-blue-600/95 py-4 flex flex-col items-center gap-4 text-blue-100 shrink-0">
              <div class="p-1.5 rounded-lg bg-white/20 text-white" title="Resumen">
                <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M3 12l2-2m0 0l7-7 7 7M5 10v10a1 1 0 001 1h3m10-11l2 2m-2-2v10a1 1 0 01-1 1h-3m-6 0a1 1 0 001-1v-4a1 1 0 011-1h2a1 1 0 011 1v4a1 1 0 001 1m-6 0h6" />
                </svg>
              </div>
              <div class="p-1.5 rounded-lg hover:bg-white/10" title="Historial">
                <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
                </svg>
              </div>
              <div class="p-1.5 rounded-lg hover:bg-white/10" title="Citas">
                <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z" />
                </svg>
              </div>
              <div class="p-1.5 rounded-lg hover:bg-white/10" title="Permisos">
                <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z" />
                </svg>
              </div>
            </div>

            <!-- Área de Widgets del Paciente -->
            <div class="p-4 flex-1 space-y-3.5">
              <!-- Cabecera Interna -->
              <div class="flex flex-wrap items-center justify-between gap-2 pb-2 border-b border-slate-200/80">
                <div>
                  <h3 class="text-sm font-bold text-slate-900">Mi Historial Clínico - Elena Rojas</h3>
                  <p class="text-[11px] text-slate-500">Grupo: O+ · Alergia registrada: Penicilina</p>
                </div>
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    handlePortalAccess("patient");
                  }}
                  class="px-2.5 py-1 rounded-lg bg-blue-600 hover:bg-blue-700 text-white text-[11px] font-semibold shadow-2xs transition-colors cursor-pointer"
                >
                  + Acceder Paciente
                </button>
              </div>

              <!-- Fila 1: Recetas Activas + Próximas Citas + QR Emergencia -->
              <div class="grid grid-cols-1 sm:grid-cols-12 gap-3">
                <!-- Mis Recetas Activas (5 cols) -->
                <div class="sm:col-span-5 bg-white p-3 rounded-xl border border-slate-200/80 shadow-2xs">
                  <div class="flex items-center justify-between mb-2">
                    <span class="text-[11px] font-bold text-slate-800">Mis Recetas Activas</span>
                    <span class="text-[10px] font-medium text-blue-600 bg-blue-50 px-1.5 py-0.5 rounded">3 activas</span>
                  </div>
                  <ul class="space-y-2 text-[11px]">
                    <li class="flex items-center justify-between bg-slate-50 px-2 py-1.5 rounded-lg">
                      <div>
                        <p class="font-semibold text-slate-800">Losartán 50 mg</p>
                        <p class="text-[10px] text-slate-500">1 cada 24h · Oral</p>
                      </div>
                      <span class="w-2 h-2 rounded-full bg-emerald-500"></span>
                    </li>
                    <li class="flex items-center justify-between bg-slate-50 px-2 py-1.5 rounded-lg">
                      <div>
                        <p class="font-semibold text-slate-800">Metformina 850 mg</p>
                        <p class="text-[10px] text-slate-500">Con el desayuno</p>
                      </div>
                      <span class="w-2 h-2 rounded-full bg-emerald-500"></span>
                    </li>
                    <li class="flex items-center justify-between bg-slate-50 px-2 py-1.5 rounded-lg">
                      <div>
                        <p class="font-semibold text-slate-800">Atorvastatina 20 mg</p>
                        <p class="text-[10px] text-slate-500">1 por la noche</p>
                      </div>
                      <span class="w-2 h-2 rounded-full bg-emerald-500"></span>
                    </li>
                  </ul>
                </div>

                <!-- Próximas Citas (4 cols) -->
                <div class="sm:col-span-4 bg-white p-3 rounded-xl border border-slate-200/80 shadow-2xs flex flex-col justify-between">
                  <div>
                    <span class="text-[11px] font-bold text-slate-800 block mb-2">Próximas Citas</span>
                    <div class="space-y-2.5 text-[11px]">
                      <div class="border-l-2 border-blue-600 pl-2">
                        <p class="font-semibold text-slate-800">Cardiología</p>
                        <p class="text-[10px] text-slate-500">18 Dic · 09:30 AM</p>
                        <p class="text-[10px] text-blue-600 font-medium">Dr. M. Paredes</p>
                      </div>
                      <div class="border-l-2 border-sky-400 pl-2">
                        <p class="font-semibold text-slate-800">Laboratorio Clínico</p>
                        <p class="text-[10px] text-slate-500">22 Dic · 07:15 AM</p>
                        <p class="text-[10px] text-slate-500">Ayuno requerido</p>
                      </div>
                    </div>
                  </div>
                  <div class="mt-2 pt-2 border-t border-slate-100 text-[10px] text-slate-400 flex items-center justify-between">
                    <span>Sincronizado</span>
                    <span class="font-mono text-emerald-600">HL7 FHIR</span>
                  </div>
                </div>

                <!-- Código QR de Emergencia IPS (3 cols) -->
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    openQrModal();
                  }}
                  class="sm:col-span-3 bg-white p-3 rounded-xl border border-slate-200/80 shadow-2xs flex flex-col items-center justify-center text-center hover:border-blue-400 transition-colors group cursor-pointer"
                  title="Haz clic para ampliar el QR de emergencia"
                >
                  <span class="text-[10px] font-bold text-slate-800 leading-tight mb-1.5">QR Emergencia (IPS)</span>
                  <div class="p-1.5 bg-slate-50 rounded-lg border border-slate-200 group-hover:scale-105 transition-transform">
                    <svg class="w-16 h-16 text-slate-900" viewBox="0 0 36 36" fill="currentColor">
                      <path d="M2 2h10v10H2V2zm2 2v6h6V4H4zm2 2h2v2H6V6zm18-4h10v10H24V2zm2 2v6h6V4h-6zm2 2h2v2h-2V6zM2 24h10v10H2V24zm2 2v6h6v-6H4zm2 2h2v2H6v-2zm10-26h2v4h-2V2zm4 2h2v2h-2V4zm-4 4h4v2h-4V8zm-2 6h2v4h-2v-4zm4 0h4v2h-4v-2zm6 0h2v4h-2v-4zm4 2h4v2h-4v-2zM2 16h6v2H2v-2zm8 2h4v4h-4v-4zm6 0h2v6h-2v-6zm4 2h4v2h-4v-2zm6 0h2v4h-2v-4zm4 2h4v2h-4v-2zM14 26h4v2h-4v-2zm6 2h2v6h-2v-6zm4 0h4v2h-4v-2zm6 2h4v4h-4v-4zm-14 2h2v2h-2v-2z" />
                    </svg>
                  </div>
                  <span class="mt-1.5 text-[9px] font-semibold text-blue-600">Acceso rápido HL7 FHIR</span>
                </button>
              </div>

              <!-- Fila 2: Resultados de Laboratorio + Signos Vitales -->
              <div class="grid grid-cols-1 sm:grid-cols-12 gap-3">
                <!-- Resultados de Laboratorio (6 cols) -->
                <div class="sm:col-span-6 bg-white p-3 rounded-xl border border-slate-200/80 shadow-2xs">
                  <span class="text-[11px] font-bold text-slate-800 block mb-2">Resultados de Laboratorio</span>
                  <div class="space-y-2 text-[11px]">
                    <div class="flex items-center justify-between p-2 rounded-lg bg-slate-50 border border-slate-100">
                      <div class="flex items-center gap-2 min-w-0">
                        <span class="p-1 rounded bg-blue-100 text-blue-700 shrink-0">
                          <svg class="w-3.5 h-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M7 21h10a2 2 0 002-2V9.414a1 1 0 00-.293-.707l-5.414-5.414A1 1 0 0012.586 3H7a2 2 0 00-2 2v14a2 2 0 002 2z" />
                          </svg>
                        </span>
                        <span class="font-medium text-slate-700 truncate">Hemograma Completo</span>
                      </div>
                      <button
                        type="button"
                        onclick={(e) => {
                          e.stopPropagation();
                          showToast("Descargando Hemograma_Completo_FHIR.pdf...");
                        }}
                        class="ml-2 px-2 py-1 rounded bg-white border border-slate-200 hover:border-blue-400 hover:text-blue-600 text-[10px] font-semibold text-slate-600 shrink-0 transition-colors cursor-pointer"
                      >
                        PDF ↓
                      </button>
                    </div>

                    <div class="flex items-center justify-between p-2 rounded-lg bg-slate-50 border border-slate-100">
                      <div class="flex items-center gap-2 min-w-0">
                        <span class="p-1 rounded bg-blue-100 text-blue-700 shrink-0">
                          <svg class="w-3.5 h-3.5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M7 21h10a2 2 0 002-2V9.414a1 1 0 00-.293-.707l-5.414-5.414A1 1 0 0012.586 3H7a2 2 0 00-2 2v14a2 2 0 002 2z" />
                          </svg>
                        </span>
                        <span class="font-medium text-slate-700 truncate">Perfil Lipídico</span>
                      </div>
                      <button
                        type="button"
                        onclick={(e) => {
                          e.stopPropagation();
                          showToast("Descargando Perfil_Lipidico_FHIR.pdf...");
                        }}
                        class="ml-2 px-2 py-1 rounded bg-white border border-slate-200 hover:border-blue-400 hover:text-blue-600 text-[10px] font-semibold text-slate-600 shrink-0 transition-colors cursor-pointer"
                      >
                        PDF ↓
                      </button>
                    </div>
                  </div>
                </div>

                <!-- Mis Signos Vitales (6 cols) -->
                <div class="sm:col-span-6 bg-white p-3 rounded-xl border border-slate-200/80 shadow-2xs">
                  <span class="text-[11px] font-bold text-slate-800 block mb-2">Mis Signos Vitales</span>
                  <div class="grid grid-cols-3 gap-2">
                    <div class="p-2 rounded-lg bg-blue-50/70 border border-blue-100 text-center">
                      <p class="text-[9px] font-medium text-slate-500">Presión Art.</p>
                      <p class="text-xs font-extrabold text-slate-900 mt-0.5">118/76</p>
                      <p class="text-[9px] text-blue-600 font-medium">mmHg</p>
                    </div>
                    <div class="p-2 rounded-lg bg-rose-50/70 border border-rose-100 text-center">
                      <p class="text-[9px] font-medium text-slate-500">Frec. Card.</p>
                      <p class="text-xs font-extrabold text-slate-900 mt-0.5">68</p>
                      <p class="text-[9px] text-rose-600 font-medium">lpm</p>
                    </div>
                    <div class="p-2 rounded-lg bg-emerald-50/70 border border-emerald-100 text-center">
                      <p class="text-[9px] font-medium text-slate-500">Glucosa</p>
                      <p class="text-xs font-extrabold text-slate-900 mt-0.5">92</p>
                      <p class="text-[9px] text-emerald-600 font-medium">mg/dL</p>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <!-- Botón Inferior Ancho: Acceder a mi Portal -->
          <div class="p-4 bg-white border-t border-slate-100 flex justify-center">
            <button
              type="button"
              onclick={(e) => {
                e.stopPropagation();
                handlePortalAccess("patient");
              }}
              class="w-full sm:w-auto sm:min-w-[230px] px-6 py-2.5 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-sm font-semibold shadow-sm shadow-blue-600/20 transition-all cursor-pointer"
            >
              Acceder a mi Portal
            </button>
          </div>
        </div>
      </div>

      <!-- TARJETA DERECHA: PORTAL MÉDICO & CLÍNICAS -->
      <div class="flex flex-col">
        <div class="flex items-center justify-between mb-3 px-1">
          <h2 class="text-base font-bold text-indigo-600 flex items-center gap-2">
            <span class="w-2.5 h-2.5 rounded-full bg-indigo-600"></span>
            Portal Médico &amp; Clínicas
          </h2>
          <span
            class="text-[11px] font-semibold px-2.5 py-0.5 rounded-full bg-indigo-100 text-indigo-700 transition-opacity {currentRole === 'clinic'
              ? 'opacity-100'
              : 'opacity-0'}"
          >
            Seleccionado
          </span>
        </div>

        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          onclick={() => selectRole("clinic")}
          class="portal-card flex-1 bg-white rounded-2xl border border-slate-200 overflow-hidden flex flex-col cursor-pointer {currentRole === 'clinic'
            ? 'portal-active-clinic'
            : 'portal-dimmed'}"
        >
          <!-- Barra superior -->
          <div class="bg-gradient-to-r from-indigo-600 to-teal-600 px-4 py-2.5 flex items-center justify-between text-white">
            <div class="flex items-center gap-2">
              <div class="w-6 h-6 rounded-lg bg-white/20 flex items-center justify-center">
                <svg class="w-3.5 h-3.5 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M19 21V5a2 2 0 00-2-2H7a2 2 0 00-2 2v16m14 0h2m-2 0h-5m-9 0H3m2 0h5" />
                </svg>
              </div>
              <span class="text-xs font-bold tracking-tight">ClickCare · Clinical Enterprise</span>
            </div>
            <div class="flex items-center gap-2">
              <span class="text-[10px] bg-black/20 px-2 py-0.5 rounded font-mono">Tenant: Clínica San Lucas</span>
            </div>
          </div>

          <!-- Cuerpo simulado -->
          <div class="flex flex-1 bg-slate-50/70">
            <!-- Mini Sidebar Índigo -->
            <div class="w-11 bg-indigo-700 py-4 flex flex-col items-center gap-4 text-indigo-200 shrink-0">
              <div class="p-1.5 rounded-lg bg-white/20 text-white" title="Consola">
                <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z" />
                </svg>
              </div>
              <div class="p-1.5 rounded-lg hover:bg-white/10" title="Pacientes">
                <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M17 20h5v-2a3 3 0 00-5.356-1.857M17 20H7m10 0v-2c0-.656-.126-1.283-.356-1.857M7 20H2v-2a3 3 0 015.356-1.857M7 20v-2c0-.656.126-1.283.356-1.857m0 0a5.002 5.002 0 019.288 0M15 7a3 3 0 11-6 0 3 3 0 016 0z" />
                </svg>
              </div>
              <div class="p-1.5 rounded-lg hover:bg-white/10" title="API FHIR">
                <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M8 9l3 3-3 3m5 0h3M5 20h14a2 2 0 002-2V6a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z" />
                </svg>
              </div>
              <div class="p-1.5 rounded-lg hover:bg-white/10" title="Auditoría">
                <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z" />
                </svg>
              </div>
            </div>

            <!-- Área de Widgets Institucionales -->
            <div class="p-4 flex-1 space-y-3.5">
              <!-- Cabecera Interna -->
              <div class="flex flex-wrap items-center justify-between gap-2 pb-2 border-b border-slate-200/80">
                <div>
                  <h3 class="text-sm font-bold text-slate-900">Consola de Gestión Médica</h3>
                  <p class="text-[11px] text-slate-500">Servidor FHIR R4 · Latencia API: 42 ms</p>
                </div>
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    handlePortalAccess("clinic");
                  }}
                  class="px-2.5 py-1 rounded-lg bg-teal-600 hover:bg-teal-700 text-white text-[11px] font-semibold shadow-2xs transition-colors cursor-pointer"
                >
                  + Nuevo Tenant / Clínica
                </button>
              </div>

              <!-- Fila 1: Fila de Pacientes Atendidos + Estadísticas Clínicas -->
              <div class="grid grid-cols-1 sm:grid-cols-12 gap-3">
                <!-- Tabla: Fila de Pacientes Atendidos (7 cols) -->
                <div class="sm:col-span-7 bg-white p-3 rounded-xl border border-slate-200/80 shadow-2xs">
                  <div class="flex items-center justify-between mb-2">
                    <span class="text-[11px] font-bold text-slate-800">Fila de Pacientes Atendidos</span>
                    <span class="text-[10px] text-slate-400">Hoy</span>
                  </div>
                  <div class="overflow-x-auto">
                    <table class="w-full text-left border-collapse text-[10px]">
                      <thead>
                        <tr class="text-slate-400 border-b border-slate-100">
                          <th class="pb-1.5 font-semibold">ID FHIR</th>
                          <th class="pb-1.5 font-semibold">Paciente</th>
                          <th class="pb-1.5 font-semibold">Hora</th>
                          <th class="pb-1.5 font-semibold text-right">Estado</th>
                        </tr>
                      </thead>
                      <tbody class="divide-y divide-slate-100">
                        <tr>
                          <td class="py-1.5 font-mono text-slate-500">#9042</td>
                          <td class="py-1.5 font-semibold text-slate-800">Elena Rojas</td>
                          <td class="py-1.5 text-slate-500">09:15</td>
                          <td class="py-1.5 text-right">
                            <span class="px-1.5 py-0.5 rounded bg-emerald-50 text-emerald-700 font-semibold">Completado</span>
                          </td>
                        </tr>
                        <tr>
                          <td class="py-1.5 font-mono text-slate-500">#9043</td>
                          <td class="py-1.5 font-semibold text-slate-800">Carlos Mendoza</td>
                          <td class="py-1.5 text-slate-500">09:40</td>
                          <td class="py-1.5 text-right">
                            <span class="px-1.5 py-0.5 rounded bg-indigo-50 text-indigo-700 font-semibold">En consulta</span>
                          </td>
                        </tr>
                        <tr>
                          <td class="py-1.5 font-mono text-slate-500">#9044</td>
                          <td class="py-1.5 font-semibold text-slate-800">Lucía Fernández</td>
                          <td class="py-1.5 text-slate-500">10:05</td>
                          <td class="py-1.5 text-right">
                            <span class="px-1.5 py-0.5 rounded bg-amber-50 text-amber-700 font-semibold">Triaje</span>
                          </td>
                        </tr>
                        <tr>
                          <td class="py-1.5 font-mono text-slate-500">#9045</td>
                          <td class="py-1.5 font-semibold text-slate-800">Jorge Silva</td>
                          <td class="py-1.5 text-slate-500">10:30</td>
                          <td class="py-1.5 text-right">
                            <span class="px-1.5 py-0.5 rounded bg-emerald-50 text-emerald-700 font-semibold">Completado</span>
                          </td>
                        </tr>
                      </tbody>
                    </table>
                  </div>
                </div>

                <!-- Estadísticas Clínicas / FHIR EHR (5 cols) -->
                <div class="sm:col-span-5 bg-white p-3 rounded-xl border border-slate-200/80 shadow-2xs flex flex-col justify-between">
                  <div>
                    <span class="text-[11px] font-bold text-slate-800 block">Estadísticas FHIR EHR</span>
                    <p class="text-[10px] text-slate-400">Consultas y Bundles/día</p>
                  </div>

                  <!-- Mini KPIs -->
                  <div class="grid grid-cols-2 gap-1.5 my-2">
                    <div class="bg-indigo-50/70 rounded-lg p-1.5">
                      <p class="text-[9px] text-indigo-700 font-medium">Atenciones</p>
                      <p class="text-xs font-extrabold text-slate-900">148 <span class="text-[9px] text-emerald-600">+12%</span></p>
                    </div>
                    <div class="bg-teal-50/70 rounded-lg p-1.5">
                      <p class="text-[9px] text-teal-700 font-medium">FHIR Sync</p>
                      <p class="text-xs font-extrabold text-slate-900">99.9%</p>
                    </div>
                  </div>

                  <!-- Gráficos SVG -->
                  <div class="grid grid-cols-2 gap-2 items-end pt-1">
                    <svg class="w-full h-11 overflow-visible" viewBox="0 0 80 35">
                      <defs>
                        <linearGradient id="indigoGrad" x1="0" y1="0" x2="0" y2="1">
                          <stop offset="0%" stop-color="#4f46e5" stop-opacity="0.25" />
                          <stop offset="100%" stop-color="#4f46e5" stop-opacity="0" />
                        </linearGradient>
                      </defs>
                      <path d="M0 28 Q 15 10, 30 22 T 60 12 T 80 6 L 80 35 L 0 35 Z" fill="url(#indigoGrad)" />
                      <path d="M0 28 Q 15 10, 30 22 T 60 12 T 80 6" fill="none" stroke="#4f46e5" stroke-width="2.2" stroke-linecap="round" />
                    </svg>
                    <svg class="w-full h-11" viewBox="0 0 70 35">
                      <rect x="4" y="18" width="8" height="17" rx="2" fill="#cbd5e1" />
                      <rect x="17" y="12" width="8" height="23" rx="2" fill="#818cf8" />
                      <rect x="30" y="15" width="8" height="20" rx="2" fill="#4f46e5" />
                      <rect x="43" y="6" width="8" height="29" rx="2" fill="#0d9488" />
                      <rect x="56" y="10" width="8" height="25" rx="2" fill="#4f46e5" />
                    </svg>
                  </div>
                </div>
              </div>

              <!-- Fila 2: Prescripciones Emitidas + Consentimientos de Pacientes -->
              <div class="grid grid-cols-1 sm:grid-cols-12 gap-3">
                <!-- Prescripciones Emitidas (6 cols) -->
                <div class="sm:col-span-6 bg-white p-3 rounded-xl border border-slate-200/80 shadow-2xs">
                  <span class="text-[11px] font-bold text-slate-800 block mb-2">Prescripciones Emitidas</span>
                  <div class="space-y-1.5 text-[10px]">
                    <div class="flex items-center justify-between p-1.5 rounded-lg bg-slate-50">
                      <div>
                        <p class="font-semibold text-slate-800">Rx #4410 · E. Rojas</p>
                        <p class="text-slate-500">MedicationRequest · Firmada</p>
                      </div>
                      <span class="px-1.5 py-0.5 rounded bg-teal-50 text-teal-700 font-semibold border border-teal-200/70">Válida</span>
                    </div>
                    <div class="flex items-center justify-between p-1.5 rounded-lg bg-slate-50">
                      <div>
                        <p class="font-semibold text-slate-800">Rx #4411 · C. Mendoza</p>
                        <p class="text-slate-500">MedicationRequest · Firmada</p>
                      </div>
                      <span class="px-1.5 py-0.5 rounded bg-teal-50 text-teal-700 font-semibold border border-teal-200/70">Válida</span>
                    </div>
                  </div>
                </div>

                <!-- Consentimientos de Pacientes (6 cols) -->
                <div class="sm:col-span-6 bg-white p-3 rounded-xl border border-slate-200/80 shadow-2xs">
                  <span class="text-[11px] font-bold text-slate-800 block mb-2">Consentimientos Multi-Tenant</span>
                  <!-- svelte-ignore a11y_click_events_have_key_events -->
                  <!-- svelte-ignore a11y_no_static_element_interactions -->
                  <div class="space-y-2 text-[10px]" onclick={(e) => e.stopPropagation()}>
                    <label class="flex items-start gap-2 cursor-pointer">
                      <input
                        type="checkbox"
                        checked
                        onchange={() => showToast("Permiso de lectura HL7 FHIR actualizado")}
                        class="mt-0.5 rounded text-indigo-600 focus:ring-indigo-500"
                      />
                      <span class="text-slate-700 leading-tight">Lectura de historial externo (Elena Rojas)</span>
                    </label>
                    <label class="flex items-start gap-2 cursor-pointer">
                      <input
                        type="checkbox"
                        checked
                        onchange={() => showToast("Auditoría de acceso clínico verificada")}
                        class="mt-0.5 rounded text-indigo-600 focus:ring-indigo-500"
                      />
                      <span class="text-slate-700 leading-tight">Interconsulta inter-clínica autorizada</span>
                    </label>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <!-- Botón Inferior Ancho: Portal Institucional -->
          <div class="p-4 bg-white border-t border-slate-100 flex justify-center">
            <button
              type="button"
              onclick={(e) => {
                e.stopPropagation();
                handlePortalAccess("clinic");
              }}
              class="w-full sm:w-auto sm:min-w-[230px] px-6 py-2.5 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white text-sm font-semibold shadow-sm shadow-indigo-600/20 transition-all cursor-pointer"
            >
              Portal Institucional
            </button>
          </div>
        </div>
      </div>
    </section>

    <!-- =====================================================================
         SECCIÓN INFERIOR DE 3 PILARES
         ===================================================================== -->
    <section id="pilares" class="mt-14 grid grid-cols-1 md:grid-cols-3 gap-6">
      <div class="bg-white rounded-2xl border border-slate-200/90 p-6 shadow-xs hover:shadow-md transition-shadow flex items-start gap-4">
        <div class="w-11 h-11 rounded-xl bg-blue-50 border border-blue-100 text-blue-600 flex items-center justify-center shrink-0">
          <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M12 18h.01M8 21h8a2 2 0 002-2V5a2 2 0 00-2-2H8a2 2 0 00-2 2v14a2 2 0 002 2z" />
          </svg>
        </div>
        <div>
          <h3 class="text-base font-bold text-slate-900">Control Total para el Paciente</h3>
          <p class="mt-1.5 text-sm text-slate-600 leading-relaxed">
            Tus datos clínicos en tu bolsillo, comparte con quien quieras mediante tokens temporales y códigos QR verificables.
          </p>
        </div>
      </div>

      <div class="bg-white rounded-2xl border border-slate-200/90 p-6 shadow-xs hover:shadow-md transition-shadow flex items-start gap-4">
        <div class="w-11 h-11 rounded-xl bg-indigo-50 border border-indigo-100 text-indigo-600 flex items-center justify-center shrink-0">
          <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
          </svg>
        </div>
        <div>
          <h3 class="text-base font-bold text-slate-900">Eficiencia para Médicos</h3>
          <p class="mt-1.5 text-sm text-slate-600 leading-relaxed">
            Ficha clínica estandarizada HL7 FHIR R4, reduce tiempos de consulta y evita la duplicidad de exámenes médicos.
          </p>
        </div>
      </div>

      <div class="bg-white rounded-2xl border border-slate-200/90 p-6 shadow-xs hover:shadow-md transition-shadow flex items-start gap-4">
        <div class="w-11 h-11 rounded-xl bg-teal-50 border border-teal-100 text-teal-600 flex items-center justify-center shrink-0">
          <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z" />
          </svg>
        </div>
        <div>
          <h3 class="text-base font-bold text-slate-900">Multi-Tenant &amp; Seguro</h3>
          <p class="mt-1.5 text-sm text-slate-600 leading-relaxed">
            Aislamiento completo de datos por clínica y organización con trazabilidad de auditoría en cada consulta clínica.
          </p>
        </div>
      </div>
    </section>
  </main>

  <!-- =====================================================================
       MODAL DE AUTENTICACIÓN ADAPTADO AL ROL (PACIENTE VS CLÍNICA)
       ===================================================================== -->
  <dialog
    bind:this={loginDialog}
    onclick={handleLoginBackdropClick}
    class="m-auto rounded-2xl border border-slate-200 max-w-md w-[calc(100%-2rem)] p-0 shadow-2xl backdrop:bg-slate-900/50 backdrop:backdrop-blur-xs"
  >
    <div class="bg-white p-6 relative">
      <button
        type="button"
        onclick={closeLoginModal}
        aria-label="Cerrar modal de inicio de sesión"
        class="absolute top-4 right-4 text-slate-400 hover:text-slate-700 p-1 rounded-lg cursor-pointer"
      >
        <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
          <path stroke-linecap="round" stroke-linejoin="round" d="M6 18L18 6M6 6l12 12" />
        </svg>
      </button>

      <LoginForm initialRole={modalRole} />
    </div>
  </dialog>

  <!-- =====================================================================
       MODAL DE VISTA RÁPIDA DE QR DE EMERGENCIA (IPS)
       ===================================================================== -->
  <dialog
    bind:this={qrDialog}
    onclick={handleQrBackdropClick}
    class="m-auto rounded-2xl border border-slate-200 max-w-sm w-[calc(100%-2rem)] p-0 shadow-2xl backdrop:bg-slate-900/50 backdrop:backdrop-blur-xs"
  >
    <div class="bg-white p-6 text-center relative">
      <button
        type="button"
        onclick={closeQrModal}
        aria-label="Cerrar modal"
        class="absolute top-4 right-4 text-slate-400 hover:text-slate-700 p-1 rounded-lg cursor-pointer"
      >
        <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
          <path stroke-linecap="round" stroke-linejoin="round" d="M6 18L18 6M6 6l12 12" />
        </svg>
      </button>

      <span class="inline-block px-2.5 py-0.5 rounded-full bg-blue-50 text-blue-700 text-[11px] font-bold mb-2">
        International Patient Summary (IPS)
      </span>
      <h3 class="text-lg font-extrabold text-slate-900">Elena Rojas · #PAT-9042</h3>
      <p class="text-xs text-slate-500 mt-0.5">
        Grupo Sanguíneo: <strong class="text-slate-800">O+</strong> · Alergias: <strong class="text-rose-600">Penicilina</strong>
      </p>

      <div class="my-5 inline-block p-4 rounded-2xl bg-slate-50 border border-slate-200">
        <svg class="w-40 h-40 text-slate-900" viewBox="0 0 36 36" fill="currentColor">
          <path d="M2 2h10v10H2V2zm2 2v6h6V4H4zm2 2h2v2H6V6zm18-4h10v10H24V2zm2 2v6h6V4h-6zm2 2h2v2h-2V6zM2 24h10v10H2V24zm2 2v6h6v-6H4zm2 2h2v2H6v-2zm10-26h2v4h-2V2zm4 2h2v2h-2V4zm-4 4h4v2h-4V8zm-2 6h2v4h-2v-4zm4 0h4v2h-4v-2zm6 0h2v4h-2v-4zm4 2h4v2h-4v-2zM2 16h6v2H2v-2zm8 2h4v4h-4v-4zm6 0h2v6h-2v-6zm4 2h4v2h-4v-2zm6 0h2v4h-2v-4zm4 2h4v2h-4v-2zM14 26h4v2h-4v-2zm6 2h2v6h-2v-6zm4 0h4v2h-4v-2zm6 2h4v4h-4v-4zm-14 2h2v2h-2v-2z" />
        </svg>
      </div>

      <p class="text-[11px] text-slate-500 font-mono bg-slate-100 py-1.5 px-3 rounded-lg">
        fhir://clickcare.com/Bundle/ips-9042
      </p>
      <button
        type="button"
        onclick={() => {
          closeQrModal();
          showToast("Enlace temporal HL7 FHIR copiado");
        }}
        class="mt-4 w-full py-2.5 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold transition-colors cursor-pointer"
      >
        Generar Token Temporal (15 min)
      </button>
    </div>
  </dialog>

  <!-- =====================================================================
       TOAST DE NOTIFICACIÓN INTERACTIVA
       ===================================================================== -->
  <div
    role="status"
    aria-live="polite"
    class="fixed bottom-5 right-5 z-50 transition-all duration-300 bg-slate-900 text-white text-xs font-medium px-4 py-3 rounded-xl shadow-lg flex items-center gap-2.5 pointer-events-none {toastVisible
      ? 'translate-y-0 opacity-100'
      : 'translate-y-20 opacity-0'}"
  >
    <span class="w-2 h-2 rounded-full bg-emerald-400"></span>
    <span>{toastMessage}</span>
  </div>
</div>

<style>
  .portal-card {
    transition:
      transform 0.35s cubic-bezier(0.22, 1, 0.36, 1),
      box-shadow 0.35s cubic-bezier(0.22, 1, 0.36, 1),
      border-color 0.35s ease,
      opacity 0.35s ease;
  }

  .portal-active-patient {
    transform: translateY(-4px);
    box-shadow:
      0 20px 35px -10px rgba(37, 99, 235, 0.16),
      0 0 0 2px #2563eb;
    border-color: #2563eb;
  }

  .portal-active-clinic {
    transform: translateY(-4px);
    box-shadow:
      0 20px 35px -10px rgba(79, 70, 229, 0.16),
      0 0 0 2px #4f46e5;
    border-color: #4f46e5;
  }

  .portal-dimmed {
    opacity: 0.88;
  }

  .portal-dimmed:hover {
    opacity: 1;
  }
</style>
