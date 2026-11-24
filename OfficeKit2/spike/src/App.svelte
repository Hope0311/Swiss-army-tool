<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { createBridge, makeFrame, type Mod } from "./bridge";

  const IDLE_MS = 30_000;
  let mods = $state<Mod[]>([]);
  let active = $state<string | null>(null);
  let open = $state<string[]>([]); // ids that currently have a frame
  let status = $state("starting...");
  let container: HTMLDivElement;

  type F = { el: HTMLIFrameElement; hiddenSince: number | null; t0: number };
  const frames = new Map<string, F>();
  const readyWaiters = new Map<string, (ms: number) => void>();
  const L = (m: string) => invoke("log_line", { msg: `[shell] ${m}` });
  const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

  const bridge = createBridge(
    (id) => mods.find((m) => m.id === id),
    (id) => {
      const f = frames.get(id);
      if (f) readyWaiters.get(id)?.(performance.now() - f.t0);
    },
  );

  function openModule(id: string): Promise<unknown> {
    const m = mods.find((x) => x.id === id);
    L(`openModule('${id}') called`);
    if (!m) return Promise.resolve(null);
    if (active && active !== id) { const p = frames.get(active); if (p) p.hiddenSince = performance.now(); }
    let f = frames.get(id);
    let result: Promise<unknown> = Promise.resolve(null);
    if (!f) {
      const el = makeFrame(m);
      const t0 = performance.now();
      f = { el, hiddenSince: null, t0 };
      frames.set(id, f);
      open = [...frames.keys()];
      let load = 0;
      result = new Promise((res) => {
        el.addEventListener("load", () => { load = performance.now() - t0; }, { once: true });
        readyWaiters.set(id, (ready) => {
          readyWaiters.delete(id);
          L(`first open '${id}': load event ${load.toFixed(0)} ms, module ready ${ready.toFixed(0)} ms`);
          res(ready);
        });
      });
      container.appendChild(el);
      bridge.register(el.contentWindow!, id);
    }
    f.hiddenSince = null;
    active = id;
    for (const [k, x] of frames) x.el.style.display = k === id ? "block" : "none";
    return result;
  }

  function showNone() {
    if (active) { const f = frames.get(active); if (f) f.hiddenSince = performance.now(); }
    active = null;
    for (const x of frames.values()) x.el.style.display = "none";
  }

  function destroy(id: string, why: string) {
    const f = frames.get(id);
    if (!f) return;
    bridge.unregister(f.el.contentWindow!);
    f.el.remove();
    frames.delete(id);
    if (active === id) active = null;
    open = [...frames.keys()];
    L(`destroyed '${id}' (${why})`);
  }

  function sweep() {
    const now = performance.now();
    for (const [id, f] of [...frames]) {
      if (f.hiddenSince !== null && now - f.hiddenSince > IDLE_MS) destroy(id, `idle > ${IDLE_MS / 1000}s`);
    }
  }

  const cmd = (id: string, c: string) => frames.get(id)?.el.contentWindow?.postMessage({ ok: 1, kind: "cmd", cmd: c }, "*");

  async function autotest() {
    const stage = async (n: string, wait = 6000) => { status = `autotest: ${n}`; await L(`STAGE ${n}`); await sleep(wait); };
    const times: number[] = [];
    for (let i = 0; i < 20; i++) times.push((await invoke<{ ms: number }>("modules_scan")).ms);
    const sorted = [...times].sort((a, b) => a - b);
    await L(`SCAN modules=${mods.length} first=${times[0].toFixed(3)}ms median=${sorted[10].toFixed(3)}ms per-module-median=${(sorted[10] / mods.length).toFixed(4)}ms`);
    await stage("idle");
    await openModule("hello"); await sleep(500); cmd("hello", "bench-ping");
    await stage("hello-open", 4000);
    await openModule("heavy");
    await stage("heavy-open");
    await openModule("nosy");
    await stage("nosy", 3000);
    // freeze (bounded 8 s) while measuring how responsive the shell and another module stay
    await openModule("freeze"); await sleep(500);
    let last = performance.now(), maxGap = 0;
    const hb = setInterval(() => { const n = performance.now(); maxGap = Math.max(maxGap, n - last); last = n; }, 50);
    cmd("freeze", "freeze-8s");
    for (let i = 0; i < 4; i++) { await sleep(1500); cmd("hello", "ping-once"); }
    await sleep(3500);
    clearInterval(hb);
    await L(`FREEZE bounded 8s loop: shell heartbeat max gap ${maxGap.toFixed(0)} ms (50 ms timer, so ~50 = fully responsive)`);
    // idle unload
    showNone();
    await stage("hidden-wait", 40_000);
    await L(`UNLOAD frames left after 40 s hidden: [${[...frames.keys()].join(",")}]`);
    await stage("after-unload");
    // endless freeze, with hello open too: does hello die with it, and does closing the frozen frame recover it?
    await openModule("hello"); await sleep(500);
    await openModule("freeze"); await sleep(500);
    last = performance.now(); maxGap = 0;
    const hb2 = setInterval(() => { const n = performance.now(); maxGap = Math.max(maxGap, n - last); last = n; }, 50);
    cmd("freeze", "freeze-endless");
    await sleep(300);
    await L("ENDLESS: asking hello to ping while freeze loops (a log line shows up only once hello is able to run)");
    cmd("hello", "ping-once");
    await stage("freeze-endless", 5000);
    await L(`FREEZE endless loop: shell heartbeat max gap during 5 s = ${maxGap.toFixed(0)} ms`);
    await L("ENDLESS: destroying the frozen frame now");
    destroy("freeze", "autotest: removing frame stuck in endless loop");
    last = performance.now(); maxGap = 0;
    await sleep(2000);
    clearInterval(hb2);
    await L(`FREEZE after destroying frame: heartbeat max gap ${maxGap.toFixed(0)} ms`);
    cmd("hello", "ping-once");
    await sleep(8000);
    await L("ENDLESS: waited 8 s after destroying the frozen frame; any hello ping line above means hello recovered");
    await stage("done", 500);
    status = "autotest done";
  }

  onMount(() => {
    (async () => {
      const scan = await invoke<{ modules: Mod[]; ms: number }>("modules_scan");
      mods = scan.modules;
      status = `${mods.length} modules, scan ${scan.ms.toFixed(3)} ms`;
      await L(`shell mounted ${performance.now().toFixed(0)} ms after page start`);
      if (await invoke<boolean>("autotest")) autotest();
    })();
    const t = setInterval(sweep, 2000);
    return () => clearInterval(t);
  });
</script>

<div class="wrap">
  <nav>
    <h1>OfficeKit2 spike</h1>
    {#each mods as m (m.id)}
      <button class:on={active === m.id} class:live={open.includes(m.id)} onclick={() => openModule(m.id)}>
        {m.name}<small>{m.hotkey ?? ""}</small>
      </button>
    {/each}
    <p class="st">{status}<br />frames alive: {open.join(", ") || "none"}</p>
  </nav>
  <main bind:this={container}>
    {#if !active}<p class="empty">Pick a module on the left.</p>{/if}
  </main>
</div>

<style>
  :global(body) { margin: 0; font: 14px system-ui, sans-serif; }
  .wrap { display: flex; height: 100vh; }
  nav { width: 200px; background: #1d3557; color: #fff; padding: 10px; box-sizing: border-box; overflow: auto; }
  h1 { font-size: 15px; margin: 4px 0 12px; }
  nav button { display: flex; justify-content: space-between; width: 100%; margin: 3px 0; padding: 8px; border: 0; border-radius: 6px; background: #2a4a7a; color: #fff; cursor: pointer; text-align: left; }
  nav button.live { outline: 1px solid #7fb3ff; }
  nav button.on { background: #3b7ddd; }
  small { opacity: .6; font-size: 10px; }
  .st { font-size: 11px; opacity: .8; }
  main { flex: 1; position: relative; }
  main :global(iframe) { position: absolute; inset: 0; width: 100%; height: 100%; border: 0; }
  .empty { padding: 20px; color: #666; }
</style>
