<script lang="ts">
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { clearAuth, loadProfileContext } from "$entities/session";
import { runWithRequirements } from "$features/profile";
import { clinicApi, type IndependentClinic } from "$shared/api";
import { rememberClinicLink } from "$shared/lib";

let name = $state("");
let subdomain = $state("");
let independent = $state(false);
let busy = $state(false);
let message = $state<string | null>(null);
let errorMessage = $state<string | null>(null);
let others = $state<IndependentClinic[]>([]);

onMount(async () => {
  try {
    others = (await clinicApi.listIndependentClinics()).clinics;
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudieron cargar tus clínicas independientes.";
  }
});

async function create(event: Event) {
  event.preventDefault();
  busy = true;
  message = null;
  errorMessage = null;
  const link = subdomain.trim().toLowerCase();
  try {
    if (independent) {
      others = (await clinicApi.createIndependentClinic(name.trim(), link)).clinics;
    } else if ((await runWithRequirements(() => clinicApi.createClinic(name.trim(), link))) === undefined) {
      return;
    } else {
      await loadProfileContext();
    }
    message = `Listo: creaste ${name.trim()}.`;
    name = "";
    subdomain = "";
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo crear la clínica.";
  } finally {
    busy = false;
  }
}

/** Cada clínica independiente tiene su cuenta: se sale y se entra por su enlace. */
async function enter(link: string) {
  clearAuth();
  rememberClinicLink(link);
  await goto("/login");
}

const FIELD = "rounded-md border border-gray-300 px-3 py-2";
</script>

{#if others.length > 0}
  <section class="mt-8 border-t border-gray-200 pt-6" data-testid="independent-clinics">
    <h2 class="text-lg font-semibold text-gray-900">Tus clínicas independientes</h2>
    <p class="text-sm text-gray-600">Cada una se administra entrando por su enlace, con tu mismo correo.</p>
    <ul class="mt-2 divide-y divide-gray-200">
      {#each others as clinic (clinic.subdomain)}
        <li class="flex items-center justify-between gap-3 py-2">
          <span class="text-gray-900">{clinic.name} <span class="text-sm text-gray-500">/c/{clinic.subdomain}</span></span>
          <button class="rounded-md border border-cyan-600 px-3 py-1 text-sm text-cyan-700" onclick={() => enter(clinic.subdomain)} type="button">
            Entrar
          </button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<section class="mt-8 border-t border-gray-200 pt-6">
  <h2 class="text-lg font-semibold text-gray-900">Nueva clínica</h2>
  {#if message}<p class="mt-2 text-sm text-emerald-700" role="status">{message}</p>{/if}
  {#if errorMessage}<p class="mt-2 text-sm text-red-700" role="alert">{errorMessage}</p>{/if}
  <form class="mt-2 space-y-3" onsubmit={create}>
    <div class="flex flex-wrap gap-3">
      <input aria-label="Nombre de la nueva clínica" bind:value={name} class={FIELD} placeholder="Nombre" required />
      <input aria-label="Enlace de la nueva clínica" bind:value={subdomain} class={FIELD} placeholder="san-borja" required />
    </div>
    <fieldset class="space-y-1 text-sm text-gray-700">
      <label class="block"><input bind:group={independent} type="radio" value={false} /> En mi red: comparte plan, pago y cuentas</label>
      <label class="block"><input bind:group={independent} type="radio" value={true} /> Independiente: plan, pago y datos aparte</label>
    </fieldset>
    <button class="rounded-md bg-cyan-600 px-4 py-2 text-sm font-medium text-white hover:bg-cyan-700 disabled:opacity-50" disabled={busy} type="submit">
      Crear clínica
    </button>
  </form>
</section>
