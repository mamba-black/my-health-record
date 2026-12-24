<script lang="ts">
import { onMount } from "svelte";
import { MEMBERSHIP_ROLE_LABELS as ROLE_LABELS } from "$entities/profile";
import { clinicApi, type Invitation, InvitationStatus, MembershipRole } from "$shared/api";
import { CLINIC_PUBLIC_PREFIX } from "$shared/config";

let {
  organizationId,
  subdomain,
  restricted = false,
}: { organizationId: string; subdomain: string; restricted?: boolean } = $props();

const STATUS_LABELS: Record<number, string> = {
  [InvitationStatus.ACTIVE]: "Vigente",
  [InvitationStatus.REDEEMED]: "Canjeada",
  [InvitationStatus.EXPIRED]: "Vencida",
  [InvitationStatus.REVOKED]: "Revocada",
};

let role = $state(MembershipRole.RECEPTIONIST);
let invitations = $state<Invitation[]>([]);
let issued = $state<{ code: string; link: string } | null>(null);
let busy = $state(false);
let errorMessage = $state<string | null>(null);

async function run(action: () => Promise<Invitation[]>) {
  busy = true;
  errorMessage = null;
  try {
    invitations = await action();
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo completar la acción.";
  } finally {
    busy = false;
  }
}

onMount(() => void run(() => clinicApi.listInvitations(organizationId)));

function issue() {
  issued = null;
  void run(async () => {
    const { code } = await clinicApi.issueInvitation(organizationId, role);
    issued = {
      code,
      link: `${location.origin}${CLINIC_PUBLIC_PREFIX}${subdomain}/unirse?codigo=${code}`,
    };
    return clinicApi.listInvitations(organizationId);
  });
}

const copy = (text: string) => void navigator.clipboard.writeText(text);
</script>

<section class="mt-4" data-testid="invitations">
  <h3 class="text-sm font-semibold text-gray-900">Invitaciones por código</h3>
  {#if !restricted}
    <div class="mt-2 flex flex-wrap items-center gap-3">
      <select bind:value={role} aria-label="Rol del código" class="rounded-md border border-gray-300 px-2 py-1 text-sm">
        <option value={MembershipRole.RECEPTIONIST}>Recepcionista</option>
        <option value={MembershipRole.PRACTITIONER}>Médico</option>
      </select>
      <button class="rounded-md bg-cyan-600 px-3 py-1 text-sm text-white hover:bg-cyan-700 disabled:opacity-50" disabled={busy} onclick={issue} type="button">
        Invitar con código
      </button>
    </div>
  {/if}
  {#if issued}
    <div class="mt-2 rounded-md border border-cyan-200 bg-cyan-50 p-3 text-sm" role="status">
      <p>
        Código: <span class="font-mono font-semibold" data-testid="invitation-code">{issued.code}</span>
        <button class="ml-2 cursor-pointer text-cyan-700 underline" onclick={() => copy(issued?.code ?? "")} type="button">Copiar código</button>
        <button class="ml-2 cursor-pointer text-cyan-700 underline" onclick={() => copy(issued?.link ?? "")} type="button">Copiar enlace</button>
      </p>
      <p class="mt-1 break-all text-gray-600">{issued.link}</p>
      <p class="mt-1 text-gray-600">Cópialo ahora: no se vuelve a mostrar. Sirve una vez y vence en 7 días.</p>
    </div>
  {/if}
  {#if errorMessage}<p class="mt-2 text-sm text-red-700" role="alert">{errorMessage}</p>{/if}
  <ul class="mt-2 divide-y divide-gray-100 text-sm">
    {#each invitations as invitation (invitation.id)}
      <li class="flex flex-wrap items-center justify-between gap-2 py-2">
        <span>
          {ROLE_LABELS[invitation.role]} · <span class="font-medium">{STATUS_LABELS[invitation.status]}</span>
          · emitida por {invitation.issuedByName}
          {#if invitation.redeemedByName}· canjeada por {invitation.redeemedByName}{/if}
          {#if invitation.revokedByName}· revocada por {invitation.revokedByName}{/if}
          {#if invitation.status === InvitationStatus.ACTIVE}
            · vence el {new Date(Number(invitation.expiresAt) * 1000).toLocaleDateString("es-PE")}
          {/if}
        </span>
        {#if invitation.status === InvitationStatus.ACTIVE}
          <button class="cursor-pointer text-red-700 underline" disabled={busy} onclick={() => run(() => clinicApi.revokeInvitation(organizationId, invitation.id))} type="button">
            Revocar
          </button>
        {/if}
      </li>
    {/each}
  </ul>
</section>
