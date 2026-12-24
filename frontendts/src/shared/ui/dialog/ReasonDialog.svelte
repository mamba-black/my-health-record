<script lang="ts">
import type { Snippet } from "svelte";

/**
 * Ventana que confirma un cambio y exige el motivo. Se monta al abrirla. Si `onconfirm`
 * falla, muestra el error y conserva lo escrito; si termina, llama a `onclose`.
 */
let {
  title,
  description,
  confirmLabel,
  danger = false,
  onconfirm,
  onclose,
  children,
}: {
  title: string;
  description?: string;
  confirmLabel: string;
  danger?: boolean;
  onconfirm: (reason: string) => Promise<void>;
  onclose: () => void;
  children?: Snippet;
} = $props();

const id = $props.id();
let dialog: HTMLDialogElement;
let reason = $state("");
let busy = $state(false);
let errorMessage = $state<string | null>(null);

$effect(() => {
  dialog.showModal();
});

async function submit(event: SubmitEvent) {
  event.preventDefault();
  if (busy) return;
  busy = true;
  errorMessage = null;
  try {
    await onconfirm(reason.trim());
    onclose();
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo completar el cambio.";
  } finally {
    busy = false;
  }
}
</script>

<dialog
  bind:this={dialog}
  aria-labelledby={`${id}-title`}
  class="m-auto w-full max-w-md rounded-2xl bg-white p-6 shadow-lg backdrop:bg-slate-900/50"
  oncancel={(event) => {
    event.preventDefault();
    if (!busy) onclose();
  }}
>
  <h2 class="text-lg font-semibold text-slate-900" id={`${id}-title`}>{title}</h2>
  {#if description}
    <p class="mt-2 text-sm text-slate-600">{description}</p>
  {/if}
  <form class="mt-4 space-y-4" onsubmit={submit}>
    {@render children?.()}
    <label class="block text-sm font-medium text-slate-700">
      Motivo
      <textarea
        bind:value={reason}
        class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm font-normal text-slate-900 focus:outline-none focus:ring-2 focus:ring-blue-500"
        required
        rows="3"
      ></textarea>
    </label>
    {#if errorMessage}
      <p class="rounded-lg border border-red-200 bg-red-50 p-3 text-sm text-red-700" role="alert">{errorMessage}</p>
    {/if}
    <div class="flex justify-end gap-3">
      <button
        class="cursor-pointer rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-50"
        disabled={busy}
        onclick={onclose}
        type="button"
      >
        Cancelar
      </button>
      <button
        class="cursor-pointer rounded-lg px-4 py-2 text-sm font-medium text-white disabled:opacity-50 {danger
          ? 'bg-red-600 hover:bg-red-700'
          : 'bg-blue-600 hover:bg-blue-700'}"
        disabled={busy || !reason.trim()}
        type="submit"
      >
        {busy ? "Guardando…" : confirmLabel}
      </button>
    </div>
  </form>
</dialog>
