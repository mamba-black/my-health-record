<script lang="ts">
import { platformApi, type SupportAgendaInfo } from "$shared/api";
import { ReasonDialog } from "$shared/ui";

let {
  organizationId,
  expiresAt,
  onopened,
}: {
  organizationId: string;
  /** Segundos Unix del acceso abierto, si lo hay. */
  expiresAt?: string;
  onopened: () => void;
} = $props();

let asking = $state(false);
let code = $state("");
let agenda = $state<SupportAgendaInfo | null>(null);
let busy = $state(false);
let notice = $state<string | null>(null);
let errorMessage = $state<string | null>(null);

const moment = new Intl.DateTimeFormat("es-PE", {
  dateStyle: "medium",
  timeStyle: "short",
  timeZone: "America/Lima",
});
const format = (seconds: string) => moment.format(Number(seconds) * 1000);
const STATUSES: Record<string, string> = {
  BOOKED: "Programada",
  ARRIVED: "Llegó",
  CANCELLED: "Cancelada",
  NOSHOW: "No vino",
  REJECTED: "Rechazada",
};

async function run(action: () => Promise<SupportAgendaInfo>) {
  busy = true;
  errorMessage = null;
  try {
    agenda = await action();
    notice = null;
    onopened();
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo completar la acción.";
  } finally {
    busy = false;
  }
}

const BUTTON =
  "cursor-pointer rounded-lg border border-slate-300 px-3 py-1.5 text-sm font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-50";
</script>

<section aria-labelledby="support-title">
  <h2 class="text-lg font-semibold" id="support-title">Soporte temporal</h2>
  <p class="mt-1 text-sm text-slate-600">
    {expiresAt
      ? `Acceso abierto hasta ${format(expiresAt)}.`
      : "El dueño puede dar acceso desde «Mis clínicas», o dictarte un código por teléfono."}
  </p>

  <div class="mt-3 flex flex-wrap items-end gap-2 text-sm">
    {#if expiresAt}
      <button class={BUTTON} disabled={busy} onclick={() => run(() => platformApi.getSupportAgenda(organizationId))} type="button">
        Ver agenda
      </button>
    {:else}
      <button class={BUTTON} onclick={() => (asking = true)} type="button">Enviar código al dueño</button>
      <form
        class="flex items-end gap-2"
        onsubmit={(event) => {
          event.preventDefault();
          void run(() => platformApi.confirmSupportCode(organizationId, code));
        }}
      >
        <label class="font-medium text-slate-700">
          Código
          <input
            autocomplete="off"
            bind:value={code}
            class="mt-1 block w-32 rounded-lg border border-slate-300 px-3 py-1.5 font-normal tabular-nums"
            inputmode="numeric"
            maxlength="6"
            type="text"
          />
        </label>
        <button class={BUTTON} disabled={busy || code.length !== 6} type="submit">Confirmar</button>
      </form>
    {/if}
  </div>

  {#if notice}<p class="mt-3 text-sm text-emerald-700" role="status">{notice}</p>{/if}
  {#if errorMessage}<p class="mt-3 text-sm text-red-700" role="alert">{errorMessage}</p>{/if}

  {#if agenda}
    <div class="mt-4 grid gap-4 text-sm sm:grid-cols-2">
      <div>
        <h3 class="font-medium">Horarios</h3>
        <ul class="mt-1 space-y-2">
          {#each agenda.practitioners as practitioner, index (index)}
            <li>
              {practitioner.name} · {practitioner.slotMinutes} min
              <span class="block text-slate-500">{practitioner.blocks.join(", ")}</span>
            </li>
          {:else}
            <li class="text-slate-500">Sin horarios.</li>
          {/each}
        </ul>
      </div>
      <div>
        <h3 class="font-medium">Citas de los próximos 14 días</h3>
        <ul class="mt-1 space-y-1">
          {#each agenda.appointments as appointment, index (index)}
            <li>
              {format(appointment.start)} · {appointment.practitionerName} ·
              {STATUSES[appointment.status] ?? appointment.status}
            </li>
          {:else}
            <li class="text-slate-500">Sin citas.</li>
          {/each}
        </ul>
      </div>
    </div>
  {/if}
</section>

{#if asking}
  <ReasonDialog
    confirmLabel="Enviar código"
    description="El código llega al correo del dueño y vence en 15 minutos."
    onclose={() => (asking = false)}
    onconfirm={async (reason) => {
      await platformApi.requestSupportCode(organizationId, reason);
      notice = "Código enviado. Pídele al dueño que te lo dicte.";
    }}
    title="Pedir acceso por teléfono"
  />
{/if}
