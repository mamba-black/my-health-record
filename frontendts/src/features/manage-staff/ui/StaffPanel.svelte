<script lang="ts">
import {
  type AdminClinicDetail,
  type AdminStaffMember,
  MembershipRole,
  MembershipStatus,
  platformApi,
} from "$shared/api";
import { ReasonDialog } from "$shared/ui";

let {
  organizationId,
  staff,
  canAdminister,
  onchange,
}: {
  organizationId: string;
  staff: AdminStaffMember[];
  canAdminister: boolean;
  onchange: (detail: AdminClinicDetail) => void;
} = $props();

const ROLES: Record<number, string> = {
  [MembershipRole.OWNER]: "Dueño",
  [MembershipRole.ADMIN]: "Administrador",
  [MembershipRole.PRACTITIONER]: "Médico",
  [MembershipRole.RECEPTIONIST]: "Recepción",
};
const STATUSES: Record<number, string> = {
  [MembershipStatus.INVITED]: "Invitado",
  [MembershipStatus.REQUESTED]: "Pidió entrar",
  [MembershipStatus.PENDING]: "Pendiente",
  [MembershipStatus.ACTIVE]: "Activo",
  [MembershipStatus.SUSPENDED]: "Bloqueado",
};
const INVITABLE = [MembershipRole.ADMIN, MembershipRole.PRACTITIONER, MembershipRole.RECEPTIONIST];

let dialog = $state<"invite" | "owner" | null>(null);
let member = $state<AdminStaffMember | null>(null);
let account = $state<AdminStaffMember | null>(null);
let email = $state("");
let role = $state(MembershipRole.RECEPTIONIST);

const blocked = $derived(member?.status === MembershipStatus.SUSPENDED);
const blockable = (status: MembershipStatus) =>
  status === MembershipStatus.ACTIVE ||
  status === MembershipStatus.PENDING ||
  status === MembershipStatus.SUSPENDED;

const open = (next: "invite" | "owner") => {
  email = "";
  dialog = next;
};
const close = () => {
  dialog = null;
  member = null;
  account = null;
};

const BUTTON =
  "cursor-pointer rounded-lg border border-slate-300 px-3 py-1.5 text-sm font-medium text-slate-700 hover:bg-slate-50 focus:outline-none focus-visible:ring-2 focus-visible:ring-blue-500";
const FIELD =
  "mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal text-slate-900 focus:outline-none focus:ring-2 focus:ring-blue-500";
</script>

<section aria-labelledby="staff-title">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <h2 class="text-lg font-semibold" id="staff-title">Personal</h2>
    <div class="flex gap-2">
      <button class={BUTTON} onclick={() => open("invite")} type="button">Invitar persona</button>
      {#if canAdminister}
        <button class={BUTTON} onclick={() => open("owner")} type="button">Cambiar dueño</button>
      {/if}
    </div>
  </div>

  <ul class="mt-3 divide-y divide-slate-200">
    {#each staff as person (person.membershipId)}
      <li class="flex flex-wrap items-center justify-between gap-3 py-2 text-sm" data-staff={person.email}>
        <div>
          <p class="font-medium text-slate-900">{person.name || person.email}</p>
          <p class="break-all text-slate-500">
            {person.email} · {ROLES[person.role]} · {STATUSES[person.status]}{person.accountBlocked ? " · Cuenta bloqueada" : ""}
          </p>
        </div>
        <div class="flex gap-2">
          {#if blockable(person.status)}
            <button class={BUTTON} onclick={() => (member = person)} type="button">
              {person.status === MembershipStatus.SUSPENDED ? "Desbloquear" : "Bloquear"}
            </button>
          {/if}
          {#if canAdminister}
            <button class={BUTTON} onclick={() => (account = person)} type="button">
              {person.accountBlocked ? "Desbloquear cuenta" : "Bloquear cuenta"}
            </button>
          {/if}
        </div>
      </li>
    {:else}
      <li class="py-2 text-sm text-slate-500">Sin personal.</li>
    {/each}
  </ul>
</section>

{#if account}
  {@const person = account}
  <ReasonDialog
    confirmLabel={person.accountBlocked ? "Desbloquear cuenta" : "Bloquear cuenta"}
    danger={!person.accountBlocked}
    description={person.accountBlocked
      ? "Podrá volver a iniciar sesión."
      : "Se cierran sus sesiones y no podrá entrar a ninguna de sus clínicas."}
    onclose={close}
    onconfirm={async (reason) =>
      onchange(
        await platformApi.setAccountBlocked(organizationId, person.membershipId, !person.accountBlocked, reason),
      )}
    title={`${person.accountBlocked ? "Desbloquear" : "Bloquear"} la cuenta de ${person.name || person.email}`}
  />
{:else if member}
  <ReasonDialog
    confirmLabel={blocked ? "Desbloquear" : "Bloquear"}
    danger={!blocked}
    description={blocked
      ? "Recupera su acceso a esta clínica."
      : "Pierde el acceso a esta clínica. Su cuenta y sus otras clínicas no cambian."}
    onclose={close}
    onconfirm={async (reason) => {
      if (!member) return;
      const change = blocked ? platformApi.unblockMember : platformApi.blockMember;
      onchange(await change(organizationId, member.membershipId, reason));
    }}
    title={`${blocked ? "Desbloquear" : "Bloquear"} a ${member.name || member.email}`}
  />
{:else if dialog}
  <ReasonDialog
    confirmLabel={dialog === "invite" ? "Enviar invitación" : "Cambiar dueño"}
    danger={dialog === "owner"}
    description={dialog === "invite"
      ? "La persona debe tener cuenta en la red de la clínica. Acepta desde «Mis clínicas»."
      : "Verifica antes que representa a la clínica. El dueño actual pierde ese rol."}
    onclose={close}
    onconfirm={async (reason) =>
      onchange(
        dialog === "invite"
          ? await platformApi.inviteMember(organizationId, email, role, reason)
          : await platformApi.changeOwner(organizationId, email, reason),
      )}
    title={dialog === "invite" ? "Invitar persona" : "Cambiar dueño"}
  >
    <label class="block text-sm font-medium text-slate-700">
      Correo
      <input autocomplete="off" bind:value={email} class={FIELD} required type="email" />
    </label>
    {#if dialog === "invite"}
      <label class="block text-sm font-medium text-slate-700">
        Rol
        <select bind:value={role} class={FIELD}>
          {#each INVITABLE as option (option)}
            <option value={option}>{ROLES[option]}</option>
          {/each}
        </select>
      </label>
    {/if}
  </ReasonDialog>
{/if}
