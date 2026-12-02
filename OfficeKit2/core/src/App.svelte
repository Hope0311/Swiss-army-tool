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

  // Tools are filed under the heading their own manifest names (`group`). Nothing is built in: tools without one are listed together,
  // and when no tool names a group at all the list is flat, with no headings.
  const groups = $derived.by(() => {
    const mods = (st?.modules ?? []).filter((m) => m.manifest);
    const by = new Map<string, Mod[]>();
    for (const m of mods) {
      const g = m.manifest!.group?.trim() ?? "";
      by.set(g, [...(by.get(g) ?? []), m]);
    }
    const named = [...by.keys()].filter((g) => g !== "").sort((x, y) => x.localeCompare(y));
    const out = named.map((g) => ({ label: g, mods: by.get(g)! }));
    const plain = by.get("") ?? [];
    if (plain.length) out.push({ label: named.length ? "Other" : "", mods: plain });
    return out;
  });
  const today = new Date().toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" });
  /** The first sentence of a tool's description, without the shortcut hints that follow it. */
  const blurb = (m: Mod) => (m.description.split(/(?<=[.!?])\s/)[0] || m.description).replace(/\.$/, "");
  const keysOf = (id: string) => (st?.hotkeys ?? []).filter((h) => h.key.startsWith(id + ":") && !h.error).map((h) => h.accel);
  const searchKey = $derived((st?.hotkeys ?? []).find((h) => h.module === "OfficeKit")?.accel ?? "Ctrl+Alt+Space");

  async function goHome() {
    view = "home";
    activeId = null;
    await invoke("module_hide_all");
  }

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
    <button class="brand" class:on={view === "home"} onclick={goHome} aria-label="OfficeKit home">
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" aria-hidden="true">
        <path d="M6 13V6M12 13V3M18 13V8" stroke-width="3" />
        <rect x="2.5" y="14" width="19" height="7" rx="2.2" fill="currentColor" stroke="none" />
      </svg>
      <span>OfficeKit</span>
    </button>
    <div class="items">
      {#if st}
        {#each groups as g (g.label)}
          <div class="group" role="group" aria-label={g.label || "Tools"}>
            {#if g.label}<div class="glabel">{g.label}</div>{/if}
            {#each g.mods as m (m.id)}
              {#each m.manifest!.contributes.pages as p, i (p.id)}
                <button
                  class="item"
                  class:on={view === "module" && activeId === m.id && (activePage === p.id || i === 0)}
                  class:off={m.status === "off"}
                  onclick={() => openModule(m, p.id)}
                >
                  <ModIcon data={m.iconData} />
                  <span class="label">{m.manifest!.contributes.pages.length > 1 ? p.title : m.name}</span>
                  {#if i === 0 && st.badges?.[m.id]}<span class="count" title="Needs your attention">{st.badges[m.id]}</span>{/if}
                  {#if m.status === "off"}<small>off</small>{:else if m.status === "unresponsive"}<span class="dot bad" role="img" title="Not responding" aria-label="Not responding"></span>{/if}
                </button>
              {/each}
            {/each}
          </div>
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
        <header>
          <div class="eyebrow">{today}</div>
          <h1>OfficeKit</h1>
          <p class="lede">Works offline. Everything is kept as plain files on this computer.</p>
          <p class="searchhint">
            <span class="keys">{#each searchKey.split("+") as k}<kbd>{k}</kbd>{/each}</span>
            <span><b>Quick Search</b> from any program: finds notes, contacts, templates and tasks. Try <code>t 10</code> for a timer or <code>r 3pm call Ahmad</code> for a reminder.</span>
          </p>
        </header>
        {#if st}
          {#each groups as g (g.label)}
            <section aria-label={g.label || "Tools"}>
              {#if g.label}<h2>{g.label}</h2>{/if}
              <div class="cards">
                {#each g.mods as m (m.id)}
                  <button class="card" onclick={() => openModule(m)}>
                    <span class="chead"><ModIcon data={m.iconData} size={22} /><b>{m.name}</b>{#if st.badges?.[m.id]}<span class="count">{st.badges[m.id]}</span>{/if}</span>
                    <span class="cdesc">{blurb(m)}</span>
                    <span class="ckeys">{#if keysOf(m.id).length}<span class="from">Anywhere:</span>{/if}{#each keysOf(m.id) as a}<span class="keys">{#each a.split("+") as k}<kbd>{k}</kbd>{/each}</span>{/each}</span>
                  </button>
                {/each}
              </div>
            </section>
          {/each}
          <p class="where">Your files: <code>{st.root}</code></p>
        {/if}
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
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    background: transparent;
    border: 0;
    color: var(--side-text);
    font-weight: 650;
    font-size: 16px;
    letter-spacing: 0.2px;
    padding: 6px 10px 12px;
    border-radius: 7px;
    text-align: left;
  }
  .brand svg {
    color: #7fa8ff;
    flex: none;
  }
  .brand:hover span {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .group + .group {
    margin-top: 10px;
  }
  .glabel {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--side-dim);
    padding: 8px 10px 3px;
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
    background: var(--primary-fill);
    color: #fff;
  }
  /* module icons are drawn in the accent colour: on the accent-coloured selected row they would vanish, so draw them white */
  .item.on :global(img.ic) {
    filter: brightness(0) invert(1);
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
    font-size: 12px;
    color: var(--side-dim);
  }
  .count {
    background: var(--primary-fill);
    color: var(--primary-text);
    border-radius: 9px;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    box-sizing: border-box;
    font-size: 12px;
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
    font-size: 13px;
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
    font-size: 13px;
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
    max-width: 920px;
    padding: 24px 36px 28px;
  }
  .eyebrow {
    font-size: 13px;
    font-weight: 600;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--dim);
  }
  .home h1 {
    margin: 0 0 2px;
    font-size: 30px;
    line-height: 1.1;
    letter-spacing: -0.02em;
    font-family: "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif;
  }
  .lede {
    margin: 0 0 12px;
    font-size: 14px;
    color: var(--dim);
  }
  .searchhint {
    display: flex;
    gap: 14px;
    align-items: center;
    margin: 0 0 8px;
    padding: 9px 14px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--primary);
    border-radius: 8px;
    background: var(--bg);
    font-size: 14px;
  }
  .searchhint code {
    white-space: nowrap;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 0 5px;
    font-size: 13px;
  }
  .keys {
    display: inline-flex;
    gap: 4px;
    flex: none;
  }
  .home h2 {
    margin: 18px 0 8px;
    font-size: 13px;
    font-weight: 600;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--dim);
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 12px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 5px;
    text-align: left;
    padding: 11px 14px;
    background: var(--panel);
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: 10px;
    transition: border-color 0.12s, box-shadow 0.12s;
  }
  .card:hover {
    border-color: var(--primary);
    box-shadow: 0 1px 0 var(--primary);
  }
  .chead {
    display: flex;
    align-items: center;
    gap: 9px;
    font-size: 15px;
  }
  .chead .count {
    margin-left: auto;
  }
  .cdesc {
    color: var(--dim);
    font-size: 13px;
    line-height: 1.4;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .from {
    font-size: 12px;
    color: var(--dim);
    align-self: center;
  }
  .ckeys {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    align-items: center;
    min-height: 22px;
  }
  .where {
    margin: 18px 0 0;
    font-size: 13px;
    color: var(--dim);
    overflow-wrap: anywhere;
  }
  .where code {
    font-size: 12px;
  }
  kbd {
    background: var(--panel);
    border: 1px solid var(--line);
    border-bottom-width: 2px;
    border-radius: 4px;
    padding: 0 6px;
    font: 600 12px/20px "Segoe UI", system-ui, sans-serif;
    color: var(--text);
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
    font-size: 13px;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
  }
</style>
