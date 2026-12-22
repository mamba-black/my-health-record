<script lang="ts">
import { onMount } from "svelte";
import { formatDateTime } from "$entities/appointment";
import { type Patient, searchClinicPatients } from "$entities/patient";
import { SlotPicker } from "$features/book-appointment";
import {
  type AppointmentInfo,
  type PublicPractitioner,
  publicSchedulingApi,
  type SlotInfo,
  schedulingApi,
} from "$shared/api";
import { log } from "$shared/lib";

/**
 * Recepción reserva en nombre de un paciente que llamó por teléfono, aunque no tenga
 * cuenta. Un médico solo reserva en su propia agenda (`onlyPractitioner`). Si puede
 * buscar pacientes (`canSearch`), elige uno ya registrado o registra uno nuevo.
 */
let {
  organizationId,
  subdomain,
  timezone,
  onlyPractitioner = null,
  canSearch = false,
  onBooked,
}: {
  organizationId: string;
  subdomain: string;
  timezone: string;
  onlyPractitioner?: string | null;
  canSearch?: boolean;
  onBooked?: (appointment: AppointmentInfo) => void;
} = $props();

let practitioners = $state<PublicPractitioner[]>([]);
let practitioner = $state<string>("");
let givenName = $state("");
let familyName = $state("");
let dni = $state("");
let phone = $state("");
let busy = $state(false);
let errorMessage = $state<string | null>(null);
let booked = $state<AppointmentInfo | null>(null);
let query = $state("");
let results = $state<Patient[] | null>(null);
let selected = $state<Patient | null>(null);
let searching = $state(false);

const fullName = (p: Patient) => [p.firstName, p.lastName, p.secondLastName].filter(Boolean).join(" ");

async function search() {
  if (query.trim().length < 2) {
    errorMessage = "Escribe al menos 2 letras o números para buscar.";
    return;
  }
  errorMessage = null;
  searching = true;
  try {
    results = await searchClinicPatients(query, subdomain);
  } catch (error) {
    log.error("No se pudo buscar pacientes", error);
    errorMessage = error instanceof Error ? error.message : "No se pudo buscar.";
  } finally {
    searching = false;
  }
}

function select(patient: Patient | null) {
  selected = patient;
  results = null;
  query = "";
  errorMessage = null;
}

async function book(slot: SlotInfo) {
  errorMessage = null;
  if (!selected && (!givenName.trim() || !familyName.trim() || !dni.trim() || !phone.trim())) {
    errorMessage = "Completa nombres, apellido paterno, DNI y teléfono del paciente.";
    return;
  }
  busy = true;
  try {
    booked = await schedulingApi.bookForPatient({
      organizationId,
      practitionerUserId: practitioner,
      start: slot.start,
      patient: selected
        ? { oneofKind: "patientId", patientId: selected.id }
        : {
            oneofKind: "newPatient",
            newPatient: {
              givenName: givenName.trim(),
              familyName: familyName.trim(),
              identifier: { identifierType: { oneofKind: "dni", dni: dni.trim() } },
              phone: phone.trim(),
            },
          },
    });
    givenName = familyName = dni = phone = "";
    selected = null;
    onBooked?.(booked);
  } catch (error) {
    log.error("No se pudo reservar por el paciente", error);
    errorMessage = error instanceof Error ? error.message : "No se pudo reservar.";
  } finally {
    busy = false;
  }
}

onMount(async () => {
  practitioners = (await publicSchedulingApi.listPractitioners(subdomain)).filter(
    (p) => !onlyPractitioner || p.userId === onlyPractitioner,
  );
  practitioner = practitioners[0]?.userId ?? "";
});
</script>

<section class="rounded-lg border border-gray-200 p-4" data-testid="book-for-patient">
  <h2 class="text-lg font-semibold text-gray-900">Reservar por un paciente</h2>
  {#if booked}
    <p class="mt-2 text-sm text-emerald-700" role="status">
      Reservaste para {booked.patientName} el {formatDateTime(booked.start, timezone)}.
    </p>
  {/if}
  {#if errorMessage}
    <p class="mt-2 text-sm text-red-700" role="alert">{errorMessage}</p>
  {/if}
  {#if canSearch && !selected}
    <div class="mt-3 flex gap-2">
      <input
        aria-label="Buscar paciente registrado"
        bind:value={query}
        class="flex-1 rounded border border-gray-300 px-2 py-1"
        onkeydown={(e) => e.key === "Enter" && search()}
        placeholder="Buscar paciente registrado por nombre o DNI"
        type="search"
      />
      <button class="rounded-md border border-cyan-600 px-3 py-1 text-sm text-cyan-700" disabled={searching} onclick={search} type="button">
        {searching ? "Buscando..." : "Buscar"}
      </button>
    </div>
    {#if results}
      <ul class="mt-2 divide-y divide-gray-200">
        {#each results as p (p.id)}
          <li>
            <button class="w-full px-2 py-1 text-left text-sm hover:bg-cyan-50" onclick={() => select(p)} type="button">
              {fullName(p)}{p.phone ? ` · ${p.phone}` : ""}
            </button>
          </li>
        {:else}
          <li class="py-1 text-sm text-gray-500">No se encontró. Regístralo abajo como paciente nuevo.</li>
        {/each}
      </ul>
    {/if}
  {/if}
  {#if selected}
    <div class="mt-3 flex items-center justify-between gap-3 rounded-md border border-cyan-200 bg-cyan-50 px-3 py-2 text-sm" data-testid="selected-patient">
      <span>Paciente: <strong>{fullName(selected)}</strong></span>
      <button class="text-cyan-700 underline" onclick={() => select(null)} type="button">Cambiar</button>
    </div>
  {:else}
    <div class="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2">
      <input aria-label="Nombres del paciente" bind:value={givenName} class="rounded border border-gray-300 px-2 py-1" placeholder="Nombres" />
      <input aria-label="Apellido paterno del paciente" bind:value={familyName} class="rounded border border-gray-300 px-2 py-1" placeholder="Apellido paterno" />
      <input aria-label="DNI del paciente" bind:value={dni} class="rounded border border-gray-300 px-2 py-1" placeholder="DNI" />
      <input aria-label="Teléfono del paciente" bind:value={phone} class="rounded border border-gray-300 px-2 py-1" placeholder="Teléfono" />
    </div>
  {/if}
  {#if practitioners.length === 0}
    <p class="mt-3 text-sm text-gray-500">No hay médicos con horario publicado.</p>
  {:else}
    <select aria-label="Médico" bind:value={practitioner} class="mt-3 rounded border border-gray-300 px-2 py-1">
      {#each practitioners as p (p.userId)}
        <option value={p.userId}>{p.name}</option>
      {/each}
    </select>
    {#if practitioner}
      <!-- Se vuelve a montar tras reservar: el cupo ocupado deja de ofrecerse. -->
      {#key `${practitioner}:${booked?.id}`}
        <SlotPicker {busy} onPick={book} practitionerUserId={practitioner} {subdomain} {timezone} />
      {/key}
    {/if}
  {/if}
</section>
