<script lang="ts">
  import { api } from "../../lib/ipc";
  import ReminderForm from "./ReminderForm.svelte";

  let flash = $state("");
  function saved(m: string) {
    flash = m;
    setTimeout(() => api.hidePopup(), 700);
  }
</script>

{#if flash}
  <div class="flash">{flash}</div>
{:else}
  <div class="pad">
    <h3 style="margin-bottom:10px">New reminder</h3>
    <ReminderForm compact onsaved={saved} oncancel={() => api.hidePopup()} />
  </div>
{/if}

<style>
  .pad { padding: 0 0 8px; }
  .pad h3 { padding: 16px 16px 0; }
  .flash { margin: auto; font-size: 17px; font-weight: 600; color: var(--ok); }
</style>
