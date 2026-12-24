<script lang="ts">
import type { Snippet } from "svelte";
import { OperatorSignInForm } from "$features/operator-sign-in";
import { closeOperatorSession, operatorSession } from "$shared/api";
import { ADMIN } from "$shared/config";

/** Marco del panel: sin sesión de operador muestra el ingreso en lugar de la página. */
let { children }: { children: Snippet } = $props();
</script>

<div class="min-h-screen bg-slate-50 px-4 pb-12 text-slate-900 sm:px-6">
  {#if $operatorSession}
    <header class="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 py-4">
      <a class="font-semibold" href={ADMIN}>ClickCare · Administración</a>
      <div class="flex items-center gap-4 text-sm">
        <span class="text-slate-600">{$operatorSession.email}</span>
        <button class="cursor-pointer font-medium text-blue-700 underline" onclick={closeOperatorSession} type="button">
          Salir
        </button>
      </div>
    </header>
    <main class="mx-auto max-w-6xl">
      {@render children()}
    </main>
  {:else}
    <main class="pt-16"><OperatorSignInForm /></main>
  {/if}
</div>
