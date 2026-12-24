<script lang="ts">
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { sessionTokens } from "$shared/api";
import { LOGIN, MY_CLINICS } from "$shared/config";
import { rememberClinicLink, rememberInviteCode } from "$shared/lib";

let { subdomain }: { subdomain: string } = $props();

// Con sesión se canjea ya; sin ella, tras entrar o registrarse.
onMount(() => {
  rememberClinicLink(subdomain);
  rememberInviteCode(page.url.searchParams.get("codigo") ?? "");
  void goto(sessionTokens.get() ? MY_CLINICS : LOGIN, { replaceState: true });
});
</script>

<p class="text-center text-sm text-gray-600">Abriendo tu invitación…</p>
