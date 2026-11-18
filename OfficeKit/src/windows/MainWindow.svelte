<script lang="ts">
  import { onMount, type Component } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api, extOf } from "../lib/ipc";
  import { db, loadAll, startSync } from "../lib/data.svelte";
  import { nav, go, ROUTES, drops, toast, fail, flushers, type Route } from "../lib/ui.svelte";
  import { applyTheme } from "../lib/util";
  import { isOn } from "../lib/modules";
  import Sidebar from "../components/Sidebar.svelte";
  import Overlays from "../components/Overlays.svelte";
  import FirstRun from "../features/FirstRun.svelte";

  const pages: Record<Route, () => Promise<{ default: Component }>> = {
    home: () => import("../features/Home.svelte"),
    pdf: () => import("../features/pdf/PdfTools.svelte"),
    images: () => import("../features/Images.svelte"),
    notes: () => import("../features/Notes.svelte"),
    templates: () => import("../features/Templates.svelte"),
    contacts: () => import("../features/Contacts.svelte"),
    reminders: () => import("../features/Reminders.svelte"),
    files: () => import("../features/files/Files.svelte"),
    settings: () => import("../features/Settings.svelte"),
  };

  let firstRun = $state<boolean | null>(null);
  let dropTarget = $state("");

  $effect(() => applyTheme(db.settings.theme));
  const enabledRoutes = $derived(ROUTES.filter((r) => isOn(db.settings.disabledModules, r)));
  // If the page being viewed gets switched off, fall back to Settings (where it was just turned off).
  $effect(() => { if (db.ready && !enabledRoutes.includes(nav.route)) go("settings"); });

  const PDF_EXT = ["pdf"];
  const IMG_EXT = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "heic", "heif"];

  function routeFor(paths: string[]): Route | null {
    if (paths.length && paths.every((p) => PDF_EXT.includes(extOf(p)))) return "pdf";
    if (paths.length && paths.every((p) => IMG_EXT.includes(extOf(p)) || !extOf(p))) return "images";
    return null;
  }

  function targetAt(x: number, y: number): string {
    const el = document.elementFromPoint(x / devicePixelRatio, y / devicePixelRatio) as HTMLElement | null;
    return el?.closest<HTMLElement>("[data-route]")?.dataset.route ?? "";
  }

  onMount(() => {
    const unsubs: Array<() => void> = [];
    (async () => {
      try {
        const boot = await api.bootstrap();
        firstRun = boot.firstRun;
        await loadAll();
        await startSync();
        const first = new URLSearchParams(location.search).get("route");
        if (first) { const [r, ...rest] = first.split("#"); if ((ROUTES as readonly string[]).includes(r)) go(r as Route, rest.length ? { id: rest.join("#") } : {}); }
        const errs = await api.hotkeyStatus();
        for (const m of Object.values(errs)) toast(m, { error: true, ms: 12000 });
      } catch (e) { fail(e); firstRun = false; }

      unsubs.push(await listen<string>("navigate", (e) => { const [r, ...rest] = e.payload.split("#"); if ((ROUTES as readonly string[]).includes(r)) go(r as Route, rest.length ? { id: rest.join("#") } : {}); }));
      unsubs.push(await listen("before-close", async () => {
        await Promise.allSettled([...flushers].map((f) => f()));
        await api.mainDestroy();
      }));
      unsubs.push(await getCurrentWebview().onDragDropEvent((ev) => {
        const p = ev.payload;
        if (p.type === "leave") { drops.over = false; dropTarget = ""; return; }
        if (p.type === "enter" || p.type === "over") { drops.over = true; dropTarget = targetAt(p.position.x, p.position.y); return; }
        drops.over = false;
        const t = targetAt(p.position.x, p.position.y);
        dropTarget = "";
        const paths = p.paths;
        const dest = (t === "pdf" || t === "images") ? (t as Route) : (nav.route === "pdf" || nav.route === "images") ? nav.route : routeFor(paths);
        if (!dest) { toast("Drop PDFs on the PDF tool or pictures on Images.", { error: true }); return; }
        go(dest);
        drops.paths = paths;
        drops.nonce++;
      }));
    })();
    return () => unsubs.forEach((u) => u());
  });

  function onkey(e: KeyboardEvent) {
    if (e.ctrlKey && !e.altKey && !e.shiftKey && /^[1-9]$/.test(e.key)) {
      e.preventDefault();
      const r = enabledRoutes[Number(e.key) - 1];
      if (r) go(r);
    }
  }
</script>

<svelte:window onkeydown={onkey} />

{#if firstRun === null}
  <div></div>
{:else if firstRun}
  <FirstRun ondone={() => (firstRun = false)} />
{:else}
  <div class="shell">
    <Sidebar {dropTarget} />
    <main>
      {#key nav.route}
        {#if enabledRoutes.includes(nav.route)}{#await pages[nav.route]() then m}
          {@const Page = m.default}
          <Page />
        {/await}{/if}
      {/key}
    </main>
    {#if drops.over}<div class="dropveil">Drop files here</div>{/if}
  </div>
{/if}
<Overlays />

<style>
  .shell { display: flex; height: 100%; }
  main { flex: 1; min-width: 0; height: 100%; }
  .dropveil { position: fixed; inset: 0; background: color-mix(in srgb, var(--accent) 14%, transparent); border: 3px dashed var(--accent); display: grid; place-items: center; font-size: 20px; font-weight: 600; color: var(--accent); pointer-events: none; z-index: 30; }
</style>
