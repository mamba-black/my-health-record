<script lang="ts">
import { type AdminClinic, type AdminClinicDetail, ClinicStatus, platformApi } from "$shared/api";
import { ReasonDialog } from "$shared/ui";

let {
  clinic,
  canAdminister,
  onchange,
}: {
  clinic: AdminClinic;
  /** Falso para operadores de soporte: estas acciones son del administrador. */
  canAdminister: boolean;
  onchange: (detail: AdminClinicDetail) => void;
} = $props();

let open = $state<"suspend" | "reactivate" | "domain" | "rename" | null>(null);
let domain = $state("");
let name = $state("");
let subdomain = $state("");

const suspended = $derived(clinic.status === ClinicStatus.SUSPENDED);
const removesDomain = $derived(!domain.trim() && clinic.customDomain !== undefined);
const close = () => (open = null);

const BUTTON =
  "cursor-pointer rounded-lg border px-4 py-2 text-sm font-medium focus:outline-none focus-visible:ring-2 focus-visible:ring-blue-500";
</script>

{#if canAdminister}
<div class="flex flex-wrap gap-2">
  <button
    class="{BUTTON} border-slate-300 text-slate-700 hover:bg-slate-50"
    onclick={() => {
      name = clinic.name;
      subdomain = clinic.subdomain;
      open = "rename";
    }}
    type="button"
  >
    Corregir datos
  </button>
  <button
    class="{BUTTON} border-slate-300 text-slate-700 hover:bg-slate-50"
    onclick={() => {
      domain = clinic.customDomain ?? "";
      open = "domain";
    }}
    type="button"
  >
    Cambiar dominio
  </button>
  {#if suspended}
    <button
      class="{BUTTON} border-blue-600 bg-blue-600 text-white hover:bg-blue-700"
      onclick={() => (open = "reactivate")}
      type="button"
    >
      Reactivar
    </button>
  {:else}
    <button
      class="{BUTTON} border-red-300 text-red-700 hover:bg-red-50"
      onclick={() => (open = "suspend")}
      type="button"
    >
      Suspender
    </button>
  {/if}
</div>
{/if}

{#if open === "suspend"}
  <ReasonDialog
    confirmLabel="Suspender clínica"
    danger
    description="Su personal y sus pacientes no podrán operar en ella hasta que la reactives. Los pagos no levantan la suspensión."
    onclose={close}
    onconfirm={async (reason) => onchange(await platformApi.suspendClinic(clinic.organizationId, reason))}
    title={`Suspender ${clinic.name}`}
  />
{:else if open === "reactivate"}
  <ReasonDialog
    confirmLabel="Reactivar clínica"
    description="Vuelve al estado que tenía antes de suspenderse."
    onclose={close}
    onconfirm={async (reason) => onchange(await platformApi.reactivateClinic(clinic.organizationId, reason))}
    title={`Reactivar ${clinic.name}`}
  />
{:else if open === "domain"}
  <ReasonDialog
    confirmLabel={removesDomain ? "Quitar dominio" : "Guardar dominio"}
    danger={removesDomain}
    onclose={close}
    onconfirm={async (reason) =>
      onchange(await platformApi.setClinicDomain(clinic.organizationId, domain, reason))}
    title={`Dominio propio de ${clinic.name}`}
  >
    <label class="block text-sm font-medium text-slate-700">
      Dominio
      <input
        autocapitalize="none"
        autocomplete="off"
        bind:value={domain}
        class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal focus:outline-none focus:ring-2 focus:ring-blue-500"
        placeholder="miclinica.com"
        spellcheck="false"
        type="text"
      />
      <span class="mt-1 block text-xs font-normal text-slate-500">
        Sin https:// ni rutas. Déjalo vacío para quitarlo.
      </span>
    </label>
  </ReasonDialog>
{:else if open === "rename"}
  <ReasonDialog
    confirmLabel="Guardar datos"
    description="Si cambias el enlace, el anterior deja de funcionar: avisa a la clínica."
    onclose={close}
    onconfirm={async (reason) =>
      onchange(await platformApi.renameClinic(clinic.organizationId, name, subdomain, reason))}
    title={`Corregir datos de ${clinic.name}`}
  >
    <label class="block text-sm font-medium text-slate-700">
      Nombre
      <input
        bind:value={name}
        class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal text-slate-900"
        required
        type="text"
      />
    </label>
    <label class="block text-sm font-medium text-slate-700">
      Enlace
      <input
        autocapitalize="none"
        bind:value={subdomain}
        class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal text-slate-900"
        required
        spellcheck="false"
        type="text"
      />
    </label>
  </ReasonDialog>
{/if}
