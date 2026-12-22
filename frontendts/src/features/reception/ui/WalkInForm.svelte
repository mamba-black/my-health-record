<script lang="ts">
import { onMount } from "svelte";
import {
  type CheckInResponse,
  DocumentCheck,
  type PublicPractitioner,
  publicSchedulingApi,
  schedulingApi,
} from "$shared/api";
import { log } from "$shared/lib";

/**
 * Atención inmediata en recepción: el paciente llega sin cita y el médico de turno lo
 * atiende como sobrecupo. No ocupa un cupo de la agenda pública y queda como llegada.
 */
let {
  organizationId,
  subdomain,
  onRegistered,
}: {
  organizationId: string;
  subdomain: string;
  onRegistered?: (result: CheckInResponse) => void;
} = $props();

let practitioners = $state<PublicPractitioner[]>([]);
let practitioner = $state<string>("");
let givenName = $state("");
let familyName = $state("");
let dni = $state("");
let phone = $state("");
let documentCheck = $state<DocumentCheck>(DocumentCheck.UNSPECIFIED);
let busy = $state(false);
let errorMessage = $state<string | null>(null);

async function register(event: Event) {
  event.preventDefault();
  errorMessage = null;
  if (!givenName.trim() || !familyName.trim() || !dni.trim() || !phone.trim()) {
    errorMessage = "Completa nombres, apellido paterno, DNI y teléfono del paciente.";
    return;
  }
  busy = true;
  try {
    const result = await schedulingApi.registerWalkIn({
      organizationId,
      practitionerUserId: practitioner,
      patient: {
        oneofKind: "newPatient",
        newPatient: {
          givenName: givenName.trim(),
          familyName: familyName.trim(),
          identifier: { identifierType: { oneofKind: "dni", dni: dni.trim() } },
          phone: phone.trim(),
        },
      },
      documentCheck,
    });
    givenName = familyName = dni = phone = "";
    documentCheck = DocumentCheck.UNSPECIFIED;
    onRegistered?.(result);
  } catch (error) {
    log.error("No se pudo registrar el sobrecupo", error);
    errorMessage = error instanceof Error ? error.message : "No se pudo registrar la atención.";
  } finally {
    busy = false;
  }
}

onMount(async () => {
  practitioners = await publicSchedulingApi.listPractitioners(subdomain);
  practitioner = practitioners[0]?.userId ?? "";
});
</script>

<section class="rounded-lg border border-amber-200 bg-amber-50/40 p-4" data-testid="walk-in-form">
  <h2 class="text-lg font-semibold text-gray-900">Atender ahora</h2>
  <p class="mt-1 text-sm text-gray-600">
    El paciente llegó sin cita: lo atiende el médico de turno como sobrecupo, sin ocupar un cupo de la agenda.
  </p>
  {#if errorMessage}
    <p class="mt-2 text-sm text-red-700" role="alert">{errorMessage}</p>
  {/if}
  {#if practitioners.length === 0}
    <p class="mt-3 text-sm text-gray-500">No hay médicos con horario publicado.</p>
  {:else}
    <form class="mt-3" onsubmit={register}>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <input aria-label="Nombres del paciente" bind:value={givenName} class="rounded border border-gray-300 px-2 py-1" placeholder="Nombres" />
        <input aria-label="Apellido paterno del paciente" bind:value={familyName} class="rounded border border-gray-300 px-2 py-1" placeholder="Apellido paterno" />
        <input aria-label="DNI del paciente" bind:value={dni} class="rounded border border-gray-300 px-2 py-1" placeholder="DNI" />
        <input aria-label="Teléfono del paciente" bind:value={phone} class="rounded border border-gray-300 px-2 py-1" placeholder="Teléfono" />
      </div>
      <div class="mt-3 flex flex-wrap items-center gap-3">
        <select aria-label="Médico" bind:value={practitioner} class="rounded border border-gray-300 px-2 py-1">
          {#each practitioners as p (p.userId)}
            <option value={p.userId}>{p.name}</option>
          {/each}
        </select>
        <select aria-label="Documento del paciente" bind:value={documentCheck} class="rounded border border-gray-300 px-2 py-1 text-sm">
          <option value={DocumentCheck.UNSPECIFIED}>Sin verificar el documento</option>
          <option value={DocumentCheck.MATCH}>Vi el documento físico y coincide</option>
          <option value={DocumentCheck.MISMATCH}>El documento no coincide</option>
        </select>
        <button class="rounded-md bg-amber-600 px-3 py-1 text-sm font-medium text-white hover:bg-amber-700 disabled:opacity-50" disabled={busy || !practitioner} type="submit">
          Atender ahora
        </button>
      </div>
    </form>
  {/if}
</section>
