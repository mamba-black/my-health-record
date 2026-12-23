<script lang="ts">
import type { Snippet } from "svelte";
import { page } from "$app/state";
import { authStore, clearAuth, showsClinics } from "$entities/session";
import {
  COMPLETE_PROFILE,
  MY_APPOINTMENTS,
  MY_CLINICS,
  PORTAL,
  ROOT,
} from "$shared/config";

let { children }: { children: Snippet } = $props();

const initials = $derived.by(() => {
  const name = ($authStore.user ?? "").trim();
  if (!name) return "PA";
  const parts = name.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  }
  return name.slice(0, 2).toUpperCase();
});

const isActive = (href: string) =>
  page.url.pathname === href ||
  (href !== PORTAL && page.url.pathname.startsWith(href));
</script>

<div class="min-h-[calc(100vh-2rem)] flex flex-col bg-slate-50 text-slate-900 antialiased rounded-2xl overflow-hidden shadow-lg border border-slate-200/80">
  <!-- Barra superior azul ClickCare · Personal Health -->
  <header class="bg-blue-600 px-4 sm:px-6 h-14 flex items-center justify-between text-white shadow-sm sticky top-0 z-30">
    <a href={PORTAL} class="flex items-center gap-2.5 hover:opacity-95 transition-opacity">
      <div class="w-8 h-8 rounded-lg bg-white/20 flex items-center justify-center shrink-0">
        <svg class="w-4 h-4 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5">
          <path d="M12 5v14M5 12h14" />
        </svg>
      </div>
      <span class="text-sm sm:text-base font-bold tracking-tight">ClickCare · Personal Health</span>
    </a>

    <div class="flex items-center gap-2.5 sm:gap-3">
      <span class="hidden sm:inline-flex items-center text-[11px] bg-blue-700/80 px-2.5 py-1 rounded-md font-mono text-blue-50">
        HL7 FHIR · Portal Paciente
      </span>
      {#if $authStore.user}
        <span class="hidden md:inline text-xs font-medium text-blue-100 max-w-[180px] truncate">
          {$authStore.user}
        </span>
      {/if}
      <a
        href={COMPLETE_PROFILE}
        title="Mi perfil"
        class="w-8 h-8 rounded-full bg-blue-100 text-blue-800 text-xs font-bold flex items-center justify-center hover:bg-white transition-colors"
      >
        {initials}
      </a>
      <button
        type="button"
        onclick={clearAuth}
        title="Cerrar sesión"
        aria-label="Cerrar sesión"
        class="px-2.5 py-1.5 rounded-lg bg-white/15 hover:bg-white/25 text-xs font-medium text-white transition-colors cursor-pointer"
      >
        Salir
      </button>
    </div>
  </header>

  <div class="flex flex-1 min-h-0">
    <!-- Sidebar Azul (Desktop / Tablet) -->
    <aside class="hidden sm:flex w-16 bg-blue-600/95 py-5 flex-col items-center justify-between text-blue-100 shrink-0">
      <nav class="flex flex-col items-center gap-3" aria-label="Navegación del portal">
        <a
          href={PORTAL}
          title="Resumen"
          aria-current={isActive(PORTAL) ? "page" : undefined}
          class={`p-2.5 rounded-xl transition-colors ${isActive(PORTAL) ? "bg-white/20 text-white shadow-xs" : "hover:bg-white/10 text-blue-100"}`}
        >
          <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M3 12l2-2m0 0l7-7 7 7M5 10v10a1 1 0 001 1h3m10-11l2 2m-2-2v10a1 1 0 01-1 1h-3m-6 0a1 1 0 001-1v-4a1 1 0 011-1h2a1 1 0 011 1v4a1 1 0 001 1m-6 0h6" />
          </svg>
        </a>

        <a
          href={MY_APPOINTMENTS}
          title="Mis citas"
          aria-current={isActive(MY_APPOINTMENTS) ? "page" : undefined}
          class={`p-2.5 rounded-xl transition-colors ${isActive(MY_APPOINTMENTS) ? "bg-white/20 text-white shadow-xs" : "hover:bg-white/10 text-blue-100"}`}
        >
          <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z" />
          </svg>
        </a>

        <a
          href={COMPLETE_PROFILE}
          title="Mi perfil y privacidad"
          aria-current={isActive(COMPLETE_PROFILE) ? "page" : undefined}
          class={`p-2.5 rounded-xl transition-colors ${isActive(COMPLETE_PROFILE) ? "bg-white/20 text-white shadow-xs" : "hover:bg-white/10 text-blue-100"}`}
        >
          <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z" />
          </svg>
        </a>

        {#if $showsClinics}
          <a
            href={MY_CLINICS}
            title="Mis clínicas"
            aria-current={isActive(MY_CLINICS) ? "page" : undefined}
            class={`p-2.5 rounded-xl transition-colors ${isActive(MY_CLINICS) ? "bg-white/20 text-white shadow-xs" : "hover:bg-white/10 text-blue-100"}`}
          >
            <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
              <path stroke-linecap="round" stroke-linejoin="round" d="M19 21V5a2 2 0 00-2-2H7a2 2 0 00-2 2v16m14 0h2m-2 0h-5m-9 0H3m2 0h5M9 7h1m-1 4h1m4-4h1m-1 4h1m-5 10v-5a1 1 0 011-1h2a1 1 0 011 1v5m-4 0h4" />
            </svg>
          </a>
        {/if}
      </nav>

      <a
        href={ROOT}
        title="Ir al inicio público"
        class="p-2.5 rounded-xl hover:bg-white/10 text-blue-100 transition-colors"
      >
        <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
          <path stroke-linecap="round" stroke-linejoin="round" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
        </svg>
      </a>
    </aside>

    <!-- Contenido principal -->
    <main class="flex-1 min-w-0 p-4 sm:p-6 lg:p-8 pb-20 sm:pb-8">
      <div class="max-w-6xl mx-auto">
        {@render children()}
      </div>
    </main>
  </div>

  <!-- Navegación inferior en móviles -->
  <nav
    class="sm:hidden fixed bottom-0 inset-x-0 bg-blue-600 text-blue-100 border-t border-blue-500 flex items-center justify-around py-2 z-30"
    aria-label="Navegación móvil"
  >
    <a
      href={PORTAL}
      class={`flex flex-col items-center gap-0.5 px-3 py-1 rounded-lg text-[11px] ${isActive(PORTAL) ? "bg-white/20 text-white font-semibold" : ""}`}
    >
      <span>Resumen</span>
    </a>
    <a
      href={MY_APPOINTMENTS}
      class={`flex flex-col items-center gap-0.5 px-3 py-1 rounded-lg text-[11px] ${isActive(MY_APPOINTMENTS) ? "bg-white/20 text-white font-semibold" : ""}`}
    >
      <span>Mis citas</span>
    </a>
    <a
      href={COMPLETE_PROFILE}
      class={`flex flex-col items-center gap-0.5 px-3 py-1 rounded-lg text-[11px] ${isActive(COMPLETE_PROFILE) ? "bg-white/20 text-white font-semibold" : ""}`}
    >
      <span>Perfil</span>
    </a>
  </nav>
</div>
