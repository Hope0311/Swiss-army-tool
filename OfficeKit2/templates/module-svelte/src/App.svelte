<script lang="ts">
  import { onMount } from "svelte";

  // `ok` is OfficeKit's SDK (typed by ok.d.ts). Everything a module can do goes through it.
  let clicks = $state(0);
  let greeting = $state("Hello");
  let lastCommand = $state("");

  onMount(() => {
    (async () => {
      clicks = (await ok.storage.get<number>("clicks")) ?? 0;
      greeting = String(await ok.settings.get("greeting"));
      ok.ready(); // tell OfficeKit the page has drawn
    })();
    const offs = [
      ok.on("settings.changed", (p: { key: string; value: unknown }) => p.key === "greeting" && (greeting = String(p.value))),
      ok.on("command", (p: { commandId?: string }) => (lastCommand = p.commandId ?? "")),
    ];
    return () => offs.forEach((off) => off());
  });

  async function click() {
    clicks++;
    await ok.storage.set("clicks", clicks); // saved for next time
  }
</script>

<div class="page">
  <div class="toolbar">
    <h1>My Tool</h1>
    <span class="badge primary right">template</span>
  </div>
  <div class="card">
    <p>{greeting}! You have clicked the button <b>{clicks}</b> times.</p>
    <div class="row">
      <button class="primary" onclick={click}>Click me</button>
      <button onclick={() => ok.ui.toast("Hello from My Tool")}>Show a message</button>
    </div>
    {#if lastCommand}<p class="muted small">Last Quick Search command: {lastCommand}</p>{/if}
  </div>
  <div class="empty">
    <strong>Start here</strong>
    Edit <code>src/App.svelte</code>, then run <code>npm run build</code>.
  </div>
</div>
