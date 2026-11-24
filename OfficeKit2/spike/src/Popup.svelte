<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { createBridge, makeFrame, type Mod } from "./bridge";

  let box: HTMLDivElement;
  const frames = new Map<string, HTMLIFrameElement>();
  let mods: Mod[] = [];
  let current = "";
  let autohide = false;

  const bridge = createBridge(
    (id) => mods.find((m) => m.id === id),
    (id) => { if (id === current) done(id); },
  );

  function done(id: string) {
    invoke("popup_ready", { id });
    if (autohide) setTimeout(() => invoke("popup_hide"), 800);
  }

  onMount(() => {
    (async () => {
      autohide = await invoke<boolean>("autotest");
      window.addEventListener("keydown", (e) => { if (e.key === "Escape") invoke("popup_hide"); });
      await listen<{ id: string; entry: string }>("popup-open", async (e) => {
        mods = (await invoke<{ modules: Mod[] }>("modules_scan")).modules;
        const m = mods.find((x) => x.id === e.payload.id);
        if (!m) return;
        current = m.id;
        for (const [k, f] of frames) f.style.display = k === m.id ? "block" : "none";
        if (!frames.has(m.id)) {
          const el = makeFrame(m, "?popup=1");
          frames.set(m.id, el);
          box.appendChild(el);
          bridge.register(el.contentWindow!, m.id);
        } else {
          requestAnimationFrame(() => done(m.id)); // already loaded: just reveal
        }
      });
    })();
  });
</script>

<div bind:this={box} class="box"></div>

<style>
  :global(body) { margin: 0; }
  .box { height: 100vh; }
  .box :global(iframe) { width: 100%; height: 100%; border: 0; }
</style>
