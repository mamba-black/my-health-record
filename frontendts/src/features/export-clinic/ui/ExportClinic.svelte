<script lang="ts">
import { clinicApi } from "$shared/api";

let { organizationId }: { organizationId: string } = $props();

let busy = $state(false);
let errorMessage = $state<string | null>(null);

async function download() {
  busy = true;
  errorMessage = null;
  try {
    const archive = await clinicApi.exportClinic(organizationId);
    const url = URL.createObjectURL(
      new Blob([new Uint8Array(archive.content)], { type: "application/zip" }),
    );
    const link = document.createElement("a");
    link.href = url;
    link.download = archive.fileName;
    link.click();
    URL.revokeObjectURL(url);
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "No se pudo exportar.";
  } finally {
    busy = false;
  }
}
</script>

<button
  class="rounded-md border border-gray-300 px-4 py-2 text-sm font-medium text-gray-700 hover:bg-gray-50 disabled:opacity-50"
  disabled={busy}
  onclick={download}
  type="button"
>
  Exportar datos
</button>
{#if errorMessage}<p class="order-last w-full text-sm text-red-700" role="alert">{errorMessage}</p>{/if}
