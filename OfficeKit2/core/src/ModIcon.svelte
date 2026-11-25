<script lang="ts">
  // A module's icon, or a neutral box when it has none (or the file couldn't be used).
  let { data = null, size = 18 }: { data?: string | null; size?: number } = $props();
</script>

{#if data}
  <img class="ic" src={data} alt="" width={size} height={size} draggable="false" />
{:else}
  <svg class="ic fallback" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M12 3 3.5 7.5v9L12 21l8.5-4.5v-9L12 3Z" />
    <path d="M3.5 7.5 12 12l8.5-4.5M12 12v9" />
  </svg>
{/if}

<style>
  .ic {
    flex: none;
    object-fit: contain;
    border-radius: 4px;
  }
  .fallback {
    opacity: 0.75;
  }
</style>
