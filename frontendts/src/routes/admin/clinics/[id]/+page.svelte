<script lang="ts">
import { page } from "$app/state";
import { AdminClinicDetailPage } from "$pages/admin-clinic-detail";
</script>

{#key page.params.id}
  <AdminClinicDetailPage organizationId={page.params.id ?? ""} />
{/key}
