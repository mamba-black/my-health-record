<script lang="ts">
import { onMount } from "svelte";
import { page } from "$app/state";
import {
  CLINIC_STATUS_LABELS,
  MEMBERSHIP_ROLE_LABELS as ROLE_LABELS,
  MEMBERSHIP_STATUS_LABELS as STATUS_LABELS,
} from "$entities/profile";
import { loadProfileContext, profileContext, restrictionMessage } from "$entities/session";
import { NewClinicForm, RequestMembershipForm, StaffPanel } from "$features/clinic-staff";
import { ExportClinic } from "$features/export-clinic";
import { runWithRequirements } from "$features/profile";
import { SupportAccess } from "$features/support-access";
import { MyPayment } from "$features/payment-proof";
import {
  ClinicStatus,
  clinicApi,
  type Membership,
  MembershipRole,
  MembershipStatus,
  ServiceRestriction,
} from "$shared/api";
import { forgetInviteCode, inviteCode, log } from "$shared/lib";

interface MembershipAction {
  label: string;
  run: () => Promise<unknown>;
}

let busy = $state<string | null>(null);
let message = $state<string | null>(null);
let errorMessage = $state<string | null>(null);

const memberships = $derived($profileContext?.memberships ?? []);

// Tras registrarse, el personal llega con la clínica a la que pide entrar.
const requestedClinic = page.url.searchParams.get("solicitar") ?? "";
const requestedRole =
  page.url.searchParams.get("rol") === "medico"
    ? MembershipRole.PRACTITIONER
    : MembershipRole.RECEPTIONIST;

/** Clínicas cuyo personal ve abierto el dueño o administrador. */
let openStaff = $state<string | null>(null);

const managesStaff = (membership: Membership) =>
  (membership.role === MembershipRole.OWNER || membership.role === MembershipRole.ADMIN) &&
  membership.status === MembershipStatus.ACTIVE;

let code = $state("");

async function redeem(value: string) {
  busy = "invitation";
  message = null;
  errorMessage = null;
  try {
    const membership = await runWithRequirements(() => clinicApi.redeemInvitation(value));
    if (membership !== undefined) {
      message = `Listo: ya eres parte de ${membership.organizationName}.`;
      code = "";
    }
    await loadProfileContext();
  } catch (error) {
    log.info("No se canjeó el código", error);
    errorMessage = error instanceof Error ? error.message : "No se pudo canjear el código.";
  } finally {
    busy = null;
  }
}

onMount(async () => {
  await loadProfileContext();
  // Llegó con un enlace o un código de invitación: se canjea una sola vez.
  const invited = page.url.searchParams.get("canjear") || inviteCode();
  forgetInviteCode();
  if (invited) await redeem(invited);
});

/** Acciones que la persona puede iniciar sobre cada membresía. */
function actionsFor(membership: Membership): MembershipAction[] {
  const actions: MembershipAction[] = [];
  if (membership.status === MembershipStatus.INVITED) {
    actions.push({
      label: "Unirme",
      run: () => clinicApi.joinClinic(membership.id),
    });
  }
  if (
    membership.role === MembershipRole.PRACTITIONER &&
    (membership.status === MembershipStatus.INVITED ||
      membership.status === MembershipStatus.PENDING)
  ) {
    actions.push({
      label: "Activar mi perfil médico",
      run: () => clinicApi.activatePractitioner(membership.id),
    });
  }
  // Restringida: ni se suma personal ni se activa nada.
  if (membership.restriction !== ServiceRestriction.NONE) return [];
  if (
    membership.role === MembershipRole.OWNER &&
    membership.status === MembershipStatus.ACTIVE &&
    membership.organizationStatus === ClinicStatus.PENDING_SETUP
  ) {
    actions.push({
      label: "Activar clínica",
      run: () => clinicApi.activateClinic(membership.organizationId),
    });
  }
  return actions;
}

async function start(membership: Membership, action: MembershipAction) {
  busy = `${membership.id}:${action.label}`;
  message = null;
  errorMessage = null;
  try {
    const result = await runWithRequirements(action.run);
    if (result !== undefined) {
      message = `Listo: ${action.label.toLowerCase()}.`;
    }
    await loadProfileContext();
  } catch (error) {
    log.error(`No se pudo ${action.label}`, error);
    errorMessage = error instanceof Error ? error.message : "No se pudo completar la acción.";
  } finally {
    busy = null;
  }
}
</script>

<div class="max-w-3xl mx-auto">
  <h1 class="text-2xl font-semibold text-gray-900">Mis clínicas</h1>
  <p class="mt-1 text-sm text-gray-600">Tus invitaciones, tus solicitudes y tu rol en cada clínica.</p>

  {#if message}
    <div class="mt-4 p-3 rounded-md bg-emerald-50 border border-emerald-200 text-sm text-emerald-800" role="status">
      {message}
    </div>
  {/if}
  {#if errorMessage}
    <div class="mt-4 p-3 rounded-md bg-red-50 border border-red-200 text-sm text-red-700" role="alert">
      {errorMessage}
    </div>
  {/if}

  {#if memberships.length === 0}
    <p class="mt-6 text-sm text-gray-500">Aún no perteneces a ninguna clínica.</p>
  {:else}
    <ul class="mt-6 divide-y divide-gray-200">
      {#each memberships as membership (membership.id)}
        <li class="py-4 flex flex-wrap items-center justify-between gap-3" data-membership={membership.id}>
          <div>
            <p class="font-medium text-gray-900">{membership.organizationName}</p>
            <p class="text-sm text-gray-600">
              {ROLE_LABELS[membership.role]} · <span data-status>{STATUS_LABELS[membership.status]}</span>
            </p>
            <p class="text-xs text-gray-500">{CLINIC_STATUS_LABELS[membership.organizationStatus]}</p>
            {#if restrictionMessage(membership)}
              <p class="mt-1 text-sm text-amber-800" data-restriction>{restrictionMessage(membership)}</p>
            {/if}
          </div>
          <div class="flex gap-2">
            {#if managesStaff(membership)}
              <button
                class="rounded-md border border-gray-300 px-4 py-2 text-sm font-medium text-gray-700 hover:bg-gray-50"
                onclick={() => (openStaff = openStaff === membership.organizationId ? null : membership.organizationId)}
                type="button"
              >
                {openStaff === membership.organizationId ? "Ocultar personal" : "Personal y solicitudes"}
              </button>
            {/if}
            {#if membership.role === MembershipRole.OWNER && membership.status === MembershipStatus.ACTIVE}
              <SupportAccess organizationId={membership.organizationId} />
              <ExportClinic organizationId={membership.organizationId} />
              <MyPayment
                organizationId={membership.organizationId}
                startOpen={membership.restriction === ServiceRestriction.TERMINATED}
              />
            {/if}
            {#each actionsFor(membership) as action (action.label)}
              <button
                class="rounded-md bg-cyan-600 px-4 py-2 text-sm font-medium text-white hover:bg-cyan-700 disabled:opacity-50"
                disabled={busy !== null}
                onclick={() => start(membership, action)}
                type="button"
              >
                {action.label}
              </button>
            {/each}
          </div>
          {#if openStaff === membership.organizationId}
            <div class="w-full">
              <StaffPanel
                organizationId={membership.organizationId}
                restricted={membership.restriction !== ServiceRestriction.NONE}
                subdomain={membership.organizationSubdomain}
              />
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if memberships.some((membership) => membership.role === MembershipRole.OWNER && membership.status === MembershipStatus.ACTIVE)}
    <NewClinicForm />
  {/if}

  <section class="mt-8 border-t border-gray-200 pt-6">
    <h2 class="text-lg font-semibold text-gray-900">Tengo un código de invitación</h2>
    <form
      class="mt-2 flex flex-wrap items-center gap-3"
      onsubmit={(event) => {
        event.preventDefault();
        if (code.trim()) void redeem(code.trim());
      }}
    >
      <input aria-label="Código de invitación" bind:value={code} class="rounded-md border border-gray-300 px-3 py-2 font-mono uppercase" placeholder="XXXX-XXXX" />
      <button class="rounded-md bg-cyan-600 px-4 py-2 text-sm font-medium text-white hover:bg-cyan-700 disabled:opacity-50" disabled={busy !== null} type="submit">
        Canjear
      </button>
    </form>
  </section>

  <section class="mt-8 border-t border-gray-200 pt-6">
    <h2 class="text-lg font-semibold text-gray-900">Pedir entrar a una clínica</h2>
    <p class="text-sm text-gray-600">
      Para trabajar en una clínica que ya existe. El dueño o un administrador aprueba tu ingreso.
    </p>
    <RequestMembershipForm
      autoSubmit={requestedClinic !== ""}
      initialRole={requestedRole}
      initialSubdomain={requestedClinic}
    />
  </section>
</div>
