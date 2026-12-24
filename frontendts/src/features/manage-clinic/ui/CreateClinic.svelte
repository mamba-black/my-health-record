<script lang="ts">
import { base } from "$app/paths";
import { type AdminClinic, platformApi } from "$shared/api";
import { ReasonDialog } from "$shared/ui";

let { oncreated }: { oncreated: () => void } = $props();

let open = $state(false);
let name = $state("");
let subdomain = $state("");
let ownerEmail = $state("");
let givenName = $state("");
let familyName = $state("");
let created = $state<AdminClinic | null>(null);
let copied = $state(false);

const link = $derived(created ? `${location.origin}${base}/c/${created.subdomain}` : "");

function start() {
  name = subdomain = ownerEmail = givenName = familyName = "";
  created = null;
  copied = false;
  open = true;
}

async function copy() {
  await navigator.clipboard.writeText(link);
  copied = true;
}

const FIELD =
  "mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal text-slate-900 focus:outline-none focus:ring-2 focus:ring-blue-500";
const LABEL = "block text-sm font-medium text-slate-700";
</script>

<button
  class="cursor-pointer rounded-lg bg-blue-600 px-4 py-2 text-sm font-medium text-white hover:bg-blue-700"
  onclick={start}
  type="button"
>
  Crear clínica
</button>

{#if created}
  <div class="mt-3 rounded-lg border border-emerald-200 bg-emerald-50 p-3 text-sm text-emerald-900" role="status">
    <p>
      {created.name} creada. Envía este enlace al dueño; entra con su cuenta de Google de ese correo, completa sus
      datos y activa la clínica.
    </p>
    <p class="mt-2 flex flex-wrap items-center gap-2">
      <code class="break-all">{link}</code>
      <button class="cursor-pointer font-medium underline" onclick={copy} type="button">
        {copied ? "Copiado" : "Copiar"}
      </button>
    </p>
  </div>
{/if}

{#if open}
  <ReasonDialog
    confirmLabel="Crear clínica"
    onclose={() => (open = false)}
    onconfirm={async (reason) => {
      const detail = await platformApi.createClinicForOwner({
        name,
        subdomain,
        ownerEmail,
        givenName,
        familyName: familyName || undefined,
        reason,
      });
      created = detail.clinic ?? null;
      oncreated();
    }}
    title="Crear clínica para un dueño"
  >
    <label class={LABEL}>
      Nombre de la clínica
      <input bind:value={name} class={FIELD} required type="text" />
    </label>
    <label class={LABEL}>
      Enlace
      <input autocapitalize="none" bind:value={subdomain} class={FIELD} placeholder="mi-clinica" required spellcheck="false" type="text" />
    </label>
    <label class={LABEL}>
      Correo de Google del dueño
      <input autocomplete="off" bind:value={ownerEmail} class={FIELD} required type="email" />
    </label>
    <label class={LABEL}>
      Nombres del dueño
      <input autocomplete="off" bind:value={givenName} class={FIELD} required type="text" />
    </label>
    <label class={LABEL}>
      Apellido
      <input autocomplete="off" bind:value={familyName} class={FIELD} type="text" />
    </label>
  </ReasonDialog>
{/if}
