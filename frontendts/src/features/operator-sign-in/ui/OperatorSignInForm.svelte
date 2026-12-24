<script lang="ts">
import { onMount } from "svelte";
import { operatorSessionExpired, platformApi } from "$shared/api";
import { decodeGoogleJwt, mountGoogleButton } from "$shared/lib";

let googleButton: HTMLDivElement;
let idToken = $state<string | null>(null);
let code = $state("");
let busy = $state(false);
let errorMessage = $state<string | null>(null);

const email = $derived(idToken ? decodeGoogleJwt(idToken)?.email : undefined);

onMount(() => {
  mountGoogleButton(
    googleButton,
    ({ credential }) => {
      errorMessage = credential ? null : "Google no entregó tu cuenta. Vuelve a intentarlo.";
      idToken = credential ?? null;
      code = "";
    },
    {
      onError: () => {
        errorMessage = "No se pudo cargar Google. Revisa tu conexión o si el navegador lo bloquea.";
      },
    },
  );
});

async function submit(event: SubmitEvent) {
  event.preventDefault();
  if (!idToken || busy) return;
  busy = true;
  errorMessage = null;
  try {
    await platformApi.signIn(idToken, code);
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo ingresar.";
    code = "";
  } finally {
    busy = false;
  }
}
</script>

<div class="mx-auto w-full max-w-sm rounded-2xl border border-slate-200 bg-white p-6 shadow-sm">
  <h1 class="text-xl font-semibold text-slate-900">Administración de ClickCare</h1>
  <p class="mt-1 text-sm text-slate-600">Solo para operadores de la plataforma.</p>

  {#if $operatorSessionExpired && !errorMessage}
    <p class="mt-4 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900" role="status">
      Tu sesión terminó. Ingresa otra vez.
    </p>
  {/if}
  {#if errorMessage}
    <p class="mt-4 rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">{errorMessage}</p>
  {/if}

  <div class="mt-5 flex min-h-10 justify-center" class:hidden={idToken !== null} bind:this={googleButton}></div>

  {#if idToken}
    <form class="mt-5 space-y-4" onsubmit={submit}>
      <p class="text-sm text-slate-700">
        Cuenta: <span class="font-medium break-all">{email ?? "Google"}</span>
        <button
          class="ml-1 cursor-pointer text-blue-700 underline"
          onclick={() => (idToken = null)}
          type="button"
        >
          Cambiar
        </button>
      </p>
      <label class="block text-sm font-medium text-slate-700">
        Código de tu app de autenticación
        <!-- svelte-ignore a11y_autofocus -->
        <input
          autocomplete="one-time-code"
          autofocus
          bind:value={code}
          class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-center text-lg tracking-[0.4em] tabular-nums focus:outline-none focus:ring-2 focus:ring-blue-500"
          inputmode="numeric"
          maxlength="6"
          pattern={"[0-9]{6}"}
          required
          title="Seis dígitos"
          type="text"
        />
      </label>
      <button
        class="w-full cursor-pointer rounded-lg bg-blue-600 px-4 py-2.5 text-sm font-medium text-white hover:bg-blue-700 disabled:opacity-50"
        disabled={busy}
        type="submit"
      >
        {busy ? "Verificando…" : "Ingresar"}
      </button>
    </form>
  {/if}
</div>
