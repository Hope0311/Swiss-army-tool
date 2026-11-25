<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { coreState, type CoreState, type Mod } from "./api";
  import Settings from "./Settings.svelte";
  import ModIcon from "./ModIcon.svelte";

  let st = $state<CoreState | null>(null);
  let view = $state<"home" | "module" | "settings">("home");
  let activeId = $state<string | null>(null);
  let activePage = $state<string | null>(null);
  let content: HTMLElement;
  let toast = $state<{ text: string; module: string } | null>(null);
  let toastTimer: ReturnType<typeof setTimeout>;
  let prompt = $state<Mod | null>(null);
  let stuck = $state<{ label: string; name: string }[]>([]);
  let settingsModule = $state<string | null>(null);

  const modal = $derived(prompt !== null || stuck.length > 0);

  async function refresh() {
    st = await coreState();
    document.documentElement.dataset.theme = st.theme;
  }

  function showToast(text: string, module = "") {
    toast = { text, module };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), 5000);
  }

  async function reportRect() {
    if (!content) return;
    const r = content.getBoundingClientRect();
    await invoke("module_set_rect", { x: r.left, y: r.top, w: r.width, h: r.height });
  }

  async function openModule(m: Mod, page?: string) {
    if (m.status === "broken") return;
    if (m.status === "off" || m.needsApproval) {
      prompt = m;
      return;
    }
    view = "module";
    activeId = m.id;
    activePage = page ?? m.manifest?.contributes.pages[0]?.id ?? null;
    await tick();
    await reportRect();
    try {
      await invoke("module_open", { id: m.id, page: page ?? null });
    } catch (e) {
      showToast(String(e));
    }
  }

  async function openSettings(module: string | null = null) {
    view = "settings";
    activeId = null;
    settingsModule = module;
    await invoke("module_hide_all");
    await invoke("modules_reload");
    await refresh();
  }

  async function allow() {
    const m = prompt!;
    prompt = null;
    try {
      await invoke("module_enable", { id: m.id });
      await refresh();
      const fresh = st!.modules.find((x) => x.id === m.id);
      if (fresh && view !== "settings") await openModule(fresh);
    } catch (e) {
      showToast(String(e));
    }
  }

  async function closeStuck(label: string) {
    stuck = stuck.filter((s) => s.label !== label);
    await invoke("module_close", { label });
    await refresh();
  }
  async function waitStuck(label: string) {
    stuck = stuck.filter((s) => s.label !== label);
    await invoke("module_wait", { label });
  }

  // hide the module while a modal is up, because module webviews draw on top of the shell
  $effect(() => {
    invoke("modules_modal", { open: modal });
  });

  onMount(() => {
    const un: Promise<() => void>[] = [];
    (async () => {
      await refresh();
      if (st!.active) {
        view = "module";
        activeId = st!.active.id;
      }
      await tick();
      await reportRect();
      requestAnimationFrame(() => requestAnimationFrame(() => invoke("app_ready")));
    })();
    un.push(
      listen<any>("navigate", async (e) => {
        await refresh();
        if (e.payload.kind === "settings") {
          view = "settings";
          activeId = null;
          await invoke("module_hide_all");
        } else {
          view = "module";
          activeId = e.payload.id;
          await tick();
          await reportRect();
        }
      }),
      listen("modules-changed", refresh),
      listen("badges-changed", refresh),
      listen("core-settings-changed", refresh),
      listen<any>("toast", (e) => showToast(e.payload.text, e.payload.module)),
      listen<any>("module-unresponsive", async (e) => {
        await refresh();
        if (!stuck.some((s) => s.label === e.payload.label)) stuck = [...stuck, { label: e.payload.label, name: e.payload.name }];
      }),
      listen<any>("module-responsive", async (e) => {
        stuck = stuck.filter((s) => s.label !== e.payload.label);
        await refresh();
      }),
    );
    const onEnable = (e: Event) => {
      const m = st?.modules.find((x) => x.id === (e as CustomEvent).detail);
      if (m) prompt = m;
    };
    window.addEventListener("ok-enable", onEnable);
    const ro = new ResizeObserver(() => reportRect());
    ro.observe(content);
    window.addEventListener("resize", reportRect);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", reportRect);
      window.removeEventListener("ok-enable", onEnable);
      un.forEach((p) => p.then((f) => f()));
    };
  });
</script>

<div class="shell">
  <nav>
    <div class="brand">OfficeKit</div>
    <div class="items">
      {#if st}
        {#each st.modules as m (m.id)}
          {#if m.manifest}
            {#each m.manifest.contributes.pages as p, i (p.id)}
              <button
                class="item"
                class:on={view === "module" && activeId === m.id && (activePage === p.id || i === 0)}
                class:off={m.status === "off"}
                onclick={() => openModule(m, p.id)}
              >
                <ModIcon data={m.iconData} />
                <span class="label">{m.manifest.contributes.pages.length > 1 ? p.title : m.name}</span>
                {#if i === 0 && st.badges?.[m.id]}<span class="count" title="Needs your attention">{st.badges[m.id]}</span>{/if}
                {#if m.status === "off"}<small>off</small>{:else}<span class="dot" class:live={m.status === "on"} class:bad={m.status === "unresponsive"}></span>{/if}
              </button>
            {/each}
          {/if}
        {/each}
        {#if st.modules.length === 0}<p class="none">No modules yet. Put a module folder in the modules folder, then open Settings.</p>{/if}
      {/if}
    </div>
    <button class="item settings" class:on={view === "settings"} onclick={() => openSettings()}>Settings</button>
  </nav>

  <main bind:this={content}>
    {#if view === "settings" && st}
      <Settings {st} {refresh} initialModule={settingsModule} />
    {:else if view === "home"}
      <div class="home">
        <h1>Welcome to OfficeKit</h1>
        <p>Pick a tool on the left, or press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd> to search.</p>
      </div>
    {/if}
  </main>

  <footer>
    {#if toast}<span class="toast"><b>{toast.module}</b> {toast.text}</span>{:else}<span class="idle">OfficeKit {st?.version ?? ""}</span>{/if}
  </footer>

  {#if prompt}
    <div class="veil">
      <div class="dialog" role="dialog" aria-label="Allow module">
        <h2>Turn on “{prompt.name}”?</h2>
        <p class="who">Made by {prompt.author || "an unknown author"} · version {prompt.version}</p>
        {#if prompt.description}<p>{prompt.description}</p>{/if}
        {#if prompt.permissions.length}
          <p>This module will be allowed to:</p>
          <ul>
            {#each prompt.permissions as p}<li class:new={!p.granted}>{p.text}</li>{/each}
          </ul>
        {:else}
          <p>It doesn't need any special permissions.</p>
        {/if}
        <p class="fine">It can never use the internet, and it can't see other tools' data.</p>
        <div class="row">
          <button class="btn" onclick={() => (prompt = null)}>Don't enable</button>
          <button class="btn primary" onclick={allow}>Allow</button>
        </div>
      </div>
    </div>
  {/if}

  {#each stuck.slice(0, 1) as s (s.label)}
    <div class="veil">
      <div class="dialog" role="alertdialog" aria-label="Not responding">
        <h2>{s.name} isn't responding</h2>
        <p>The rest of OfficeKit is fine. You can close it (unsaved work in it is lost) or wait a little longer.</p>
        <div class="row">
          <button class="btn" onclick={() => waitStuck(s.label)}>Wait</button>
          <button class="btn primary" onclick={() => closeStuck(s.label)}>Close it</button>
        </div>
      </div>
    </div>
  {/each}
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 210px 1fr;
    grid-template-rows: 1fr 28px;
    height: 100vh;
  }
  nav {
    grid-row: 1 / 3;
    background: var(--side);
    color: var(--side-text);
    display: flex;
    flex-direction: column;
    padding: 12px 10px;
    box-sizing: border-box;
  }
  .brand {
    font-weight: 650;
    font-size: 16px;
    letter-spacing: 0.2px;
    padding: 4px 8px 14px;
  }
  .items {
    flex: 1;
    overflow: auto;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    text-align: left;
    background: transparent;
    border: 0;
    color: var(--side-text);
    padding: 8px 10px;
    border-radius: 7px;
    margin: 2px 0;
    transition: background 0.12s;
  }
  .item:hover {
    background: rgba(255, 255, 255, 0.07);
  }
  .item.on {
    background: var(--primary);
    color: #fff;
  }
  .item.off {
    color: var(--side-dim);
  }
  .item .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .item.off :global(.ic) {
    opacity: 0.5;
  }
  .item small {
    margin-left: auto;
    font-size: 11px;
    color: var(--side-dim);
  }
  .count {
    background: var(--primary);
    color: var(--primary-text);
    border-radius: 9px;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    box-sizing: border-box;
    font-size: 11px;
    font-weight: 650;
    line-height: 18px;
    text-align: center;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--side-dim);
    opacity: 0.5;
  }
  .dot.live {
    background: #5ee49a;
    opacity: 1;
  }
  .dot.bad {
    background: #ff8a8a;
    opacity: 1;
  }
  .settings {
    margin-top: 8px;
    border-top: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 0 0 7px 7px;
    padding-top: 12px;
  }
  .none {
    color: var(--side-dim);
    font-size: 12px;
    padding: 6px 10px;
  }
  main {
    position: relative;
    overflow: auto;
    background: var(--panel);
    min-width: 0;
  }
  footer {
    background: var(--bg);
    border-top: 1px solid var(--line);
    padding: 0 12px;
    display: flex;
    align-items: center;
    font-size: 12px;
    color: var(--dim);
  }
  .toast {
    color: var(--text);
    animation: pop 0.18s ease-out;
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  .home {
    padding: 36px;
  }
  .home h1 {
    margin: 0 0 8px;
    font-size: 22px;
  }
  kbd {
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 0 5px;
    font-size: 12px;
  }
  .veil {
    position: fixed;
    inset: 0;
    background: rgba(8, 12, 20, 0.45);
    display: grid;
    place-items: center;
    animation: fade 0.15s ease-out;
    z-index: 10;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  .dialog {
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 20px 22px;
    width: min(440px, 90vw);
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.35);
    animation: rise 0.18s ease-out;
  }
  @keyframes rise {
    from {
      transform: translateY(8px) scale(0.98);
      opacity: 0;
    }
  }
  .dialog h2 {
    margin: 0 0 4px;
    font-size: 18px;
  }
  .who {
    color: var(--dim);
    margin: 0 0 10px;
  }
  ul {
    margin: 6px 0 10px;
    padding-left: 20px;
  }
  li.new {
    font-weight: 600;
  }
  .fine {
    color: var(--dim);
    font-size: 12px;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
  }
</style>
