<script lang="ts">
import { PLAN_LABELS } from "$entities/subscription";
import { type NetworkSubscriptionInfo, platformApi, SubscriptionPlan } from "$shared/api";
import { ReasonDialog } from "$shared/ui";

let {
  subscription,
  onchange,
  onclose,
}: {
  subscription: NetworkSubscriptionInfo;
  onchange: (subscription: NetworkSubscriptionInfo) => void;
  onclose: () => void;
} = $props();

// La ventana se monta al abrirla: parte del plan de ese momento.
// svelte-ignore state_referenced_locally
let plan = $state(subscription.plan);
// svelte-ignore state_referenced_locally
let practitioners = $state(subscription.contractedPractitioners);

const startsPaying = $derived(
  subscription.plan === SubscriptionPlan.FREE && plan !== SubscriptionPlan.FREE,
);
</script>

<ReasonDialog
  confirmLabel="Cambiar plan"
  description="Aplica a todas las clínicas de la red."
  {onclose}
  onconfirm={async (reason) =>
    onchange(
      await platformApi.changePlan({
        networkId: subscription.networkId,
        plan,
        contractedPractitioners: practitioners,
        reason,
      }),
    )}
  title="Cambiar plan"
>
  <label class="block text-sm font-medium text-slate-700">
    Plan
    <select
      bind:value={plan}
      class="mt-1 w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm font-normal"
    >
      <option value={SubscriptionPlan.FREE}>{PLAN_LABELS[SubscriptionPlan.FREE]}</option>
      <option value={SubscriptionPlan.AGENDA}>{PLAN_LABELS[SubscriptionPlan.AGENDA]}</option>
      <option disabled value={SubscriptionPlan.CLINIC}>
        {PLAN_LABELS[SubscriptionPlan.CLINIC]} (aún no disponible)
      </option>
    </select>
  </label>
  <label class="block text-sm font-medium text-slate-700">
    Médicos contratados
    <input
      bind:value={practitioners}
      class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal"
      max="1000"
      min="1"
      required
      step="1"
      type="number"
    />
  </label>
  {#if startsPaying}
    <p class="rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900">
      La red quedará en gracia desde hoy hasta que registres su primer pago.
    </p>
  {/if}
</ReasonDialog>
