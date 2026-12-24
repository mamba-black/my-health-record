<script lang="ts">
import { page } from "$app/state";
import { JoinClinicPage } from "$pages/join-clinic";
</script>

<JoinClinicPage subdomain={page.params.subdomain ?? ""} />
