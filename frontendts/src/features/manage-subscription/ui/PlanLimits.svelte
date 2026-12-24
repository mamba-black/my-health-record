<script lang="ts">
import { PLAN_LABELS } from "$entities/subscription";
import { platformApi, type PlanSettingsInfo, SubscriptionPlan } from "$shared/api";
import { ReasonDialog } from "$shared/ui";

let open = $state(false);
let plans = $state<PlanSettingsInfo[]>([]);
let editing = $state<PlanSettingsInfo | null>(null);
let practitioners = $state("");
let appointments = $state("");
let errorMessage = $state<string | null>(null);

async function toggle() {
  open = !open;
  if (!open) return;
  errorMessage = null;
  try {
    plans = await platformApi.getPlanSettings();
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudieron cargar los límites.";
  }
}

function edit(plan: PlanSettingsInfo) {
  practitioners = plan.maxPractitioners?.toString() ?? "";
  appointments = plan.appointmentsPerMonth?.toString() ?? "";
  editing = plan;
}

/** Vacío es sin límite. */
function toLimit(text: string | number): number | undefined {
  const value = String(text ?? "").trim();
  if (!value) return undefined;
  const number = Number(value);
  if (!Number.isInteger(number) || number < 1) throw new Error("Escribe números enteros mayores que cero.");
  return number;
}

const FIELD = "mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal text-slate-900";
</script>

<button
  class="cursor-pointer rounded-lg border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
  onclick={toggle}
  type="button"
>
  Límites de los planes
</button>

{#if open}
  <div class="order-last w-full rounded-lg border border-slate-200 bg-white p-4 text-sm">
    {#if errorMessage}<p class="text-red-700" role="alert">{errorMessage}</p>{/if}
    <ul class="divide-y divide-slate-100">
      {#each plans as plan (plan.plan)}
        <li class="flex flex-wrap items-center justify-between gap-3 py-2">
          <span>
            <span class="font-medium">{PLAN_LABELS[plan.plan]}</span> ·
            {plan.plan === SubscriptionPlan.FREE ? `${plan.maxPractitioners} médicos` : "médicos contratados"} ·
            {plan.appointmentsPerMonth ? `${plan.appointmentsPerMonth} citas al mes` : "citas sin límite"}
          </span>
          <button class="cursor-pointer font-medium text-blue-700 underline" onclick={() => edit(plan)} type="button">
            Cambiar
          </button>
        </li>
      {/each}
    </ul>
  </div>
{/if}

{#if editing}
  {@const plan = editing}
  <ReasonDialog
    confirmLabel="Guardar límites"
    description="Vale para todas las clínicas con este plan."
    onclose={() => (editing = null)}
    onconfirm={async (reason) => {
      plans = await platformApi.updatePlanSettings(
        {
          plan: plan.plan,
          maxPractitioners: toLimit(practitioners),
          appointmentsPerMonth: toLimit(appointments),
        },
        reason,
      );
    }}
    title={`Límites del plan ${PLAN_LABELS[plan.plan]}`}
  >
    {#if plan.plan === SubscriptionPlan.FREE}
      <label class="block text-sm font-medium text-slate-700">
        Médicos
        <input bind:value={practitioners} class={FIELD} min="1" required type="number" />
      </label>
    {/if}
    <label class="block text-sm font-medium text-slate-700">
      Citas al mes
      <input bind:value={appointments} class={FIELD} min="1" placeholder="Vacío: sin límite" type="number" />
    </label>
  </ReasonDialog>
{/if}
