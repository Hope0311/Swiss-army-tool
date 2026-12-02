<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { accelFromEvent, type CoreState, type HotkeyRow, type Mod } from "./api";
  import ModIcon from "./ModIcon.svelte";

  let { st, refresh, initialModule = null }: { st: CoreState; refresh: () => Promise<void>; initialModule?: string | null } = $props();

  let tab = $state<string>(initialModule ? `mod:${initialModule}` : "general");
  let autostart = $state(false);
  let recording = $state<string | null>(null);
  let note = $state("");
  let reloadMs = $state<number | null>(null);
  // changing the data folder: the folder the person picked, waiting for "Use this folder"
  let newDir = $state<string | null>(null);
  let copyData = $state(true);
  let moving = $state(false);

  const withSettings = $derived(st.modules.filter((m) => m.status !== "broken" && (m.manifest?.contributes.settings.length ?? 0) > 0));
  const current = $derived(tab.startsWith("mod:") ? st.modules.find((m) => m.id === tab.slice(4)) : undefined);

  onMount(async () => {
    autostart = await invoke<boolean>("autostart_get");
  });

  async function say(p: Promise<unknown>) {
    try {
      await p;
      note = "";
    } catch (e) {
      note = String(e);
    }
    await refresh();
  }

  const setCore = (key: string, value: unknown) => say(invoke("settings_set", { key, value }));
  const setAuto = async (on: boolean) => {
    autostart = on;
    await say(invoke("autostart_set", { on }));
    autostart = await invoke<boolean>("autostart_get");
  };

  async function chooseDir() {
    try {
      const p = await invoke<string | null>("data_dir_pick");
      if (p) {
        newDir = p;
        copyData = true;
        note = "";
      }
    } catch (e) {
      note = String(e);
    }
  }

  async function useDir() {
    if (!newDir) return;
    moving = true;
    try {
      await invoke("data_dir_set", { path: newDir, copy: copyData });
    } catch (e) {
      note = String(e);
      moving = false;
    }
  }

  async function reload() {
    const r = await invoke<{ ms: number }>("modules_reload");
    reloadMs = r.ms;
    await refresh();
  }

  async function toggle(m: Mod) {
    if (m.status === "on" || m.status === "unresponsive") await say(invoke("module_disable", { id: m.id }));
    else window.dispatchEvent(new CustomEvent("ok-enable", { detail: m.id }));
  }

  async function enable(m: Mod) {
    await say(invoke("module_enable", { id: m.id }));
  }

  function keydown(e: KeyboardEvent, row: HotkeyRow) {
    if (recording !== row.key) return;
    e.preventDefault();
    if (e.key === "Escape") {
      recording = null;
      return;
    }
    const a = accelFromEvent(e);
    if (a) {
      recording = null;
      say(invoke("hotkey_set", { key: row.key, accel: a }));
    }
  }

  const statusText = (m: Mod) => ({ on: "On", off: "Off", broken: "Broken", unresponsive: "Not responding" })[m.status];
  const setModSetting = (m: Mod, key: string, value: unknown) => say(invoke("module_setting_set", { id: m.id, key, value }));
</script>

<div class="wrap">
  <aside>
    <button class:on={tab === "general"} onclick={() => (tab = "general")}>General</button>
    <button class:on={tab === "hotkeys"} onclick={() => (tab = "hotkeys")}>Hotkeys</button>
    <button class:on={tab === "modules"} onclick={() => (tab = "modules")}>Modules</button>
    {#if withSettings.length}<div class="sep">Tool settings</div>{/if}
    {#each withSettings as m (m.id)}
      <button class:on={tab === "mod:" + m.id} onclick={() => (tab = "mod:" + m.id)}>{m.name}</button>
    {/each}
  </aside>

  <section>
    {#if note}<p class="err">{note}</p>{/if}

    {#if tab === "general"}
      <h2>General</h2>
      <label class="field">
        <span>Theme</span>
        <select value={st.theme} onchange={(e) => setCore("theme", e.currentTarget.value)}>
          <option value="system">Match Windows</option>
          <option value="light">Light</option>
          <option value="dark">Dark</option>
        </select>
      </label>
      <label class="field">
        <span>Start with Windows</span>
        <input type="checkbox" checked={autostart} onchange={(e) => setAuto(e.currentTarget.checked)} />
      </label>
      <label class="field">
        <span>Close idle tools after (minutes)</span>
        <input type="number" min="1" max="240" value={st.idleMinutes} onchange={(e) => setCore("idleMinutes", Number(e.currentTarget.value))} />
      </label>
      <div class="field">
        <span>Data folder{st.portable ? " (portable mode)" : ""}</span>
        <code>{st.root}</code>
        <button class="btn" onclick={() => invoke("open_data_folder")}>Open</button>
        <button class="btn" disabled={st.portable || moving} onclick={chooseDir} title={st.portable ? "Portable mode keeps the data next to the program" : ""}>Change…</button>
      </div>
      {#if st.portable}<p class="dim">Portable mode is on: your data lives in the “OfficeKit2-data” folder next to the program, so it can't be moved from here.</p>{/if}
      {#if newDir}
        <div class="move">
          <p>Use <code>{newDir}</code> as the data folder?</p>
          <label class="radio"><input type="radio" name="mv" checked={copyData} onchange={() => (copyData = true)} /> Copy my notes and settings there (recommended). The old folder is left untouched.</label>
          <label class="radio"><input type="radio" name="mv" checked={!copyData} onchange={() => (copyData = false)} /> Start there without copying anything.</label>
          <p class="dim">OfficeKit will restart to switch over.</p>
          <div class="bar">
            <button class="btn primary" disabled={moving} onclick={useDir}>{moving ? "Switching…" : "Use this folder"}</button>
            <button class="btn" disabled={moving} onclick={() => (newDir = null)}>Cancel</button>
          </div>
        </div>
      {/if}
    {:else if tab === "hotkeys"}
      <h2>Hotkeys</h2>
      <p class="dim">Click “Change”, then press the keys you want. Esc cancels.</p>
      {#each st.hotkeys as r (r.key)}
        <div class="hk">
          <div class="name"><b>{r.title}</b><small>{r.module}</small></div>
          <button class="btn keybtn" class:rec={recording === r.key} onclick={() => (recording = r.key)} onkeydown={(e) => keydown(e, r)} onblur={() => (recording = null)}>
            {recording === r.key ? "Press the keys…" : r.accel}
          </button>
          {#if r.accel !== r.default}<button class="btn" onclick={() => say(invoke("hotkey_set", { key: r.key, accel: "" }))}>Reset</button>{/if}
          {#if r.error}<p class="err full">{r.error}</p>{/if}
        </div>
      {/each}
    {:else if tab === "modules"}
      <h2>Modules</h2>
      <div class="bar">
        <button class="btn" onclick={() => invoke("open_modules_folder")}>Open modules folder</button>
        <button class="btn" onclick={reload}>Reload modules</button>
        {#if reloadMs !== null}<small class="dim">scanned in {reloadMs.toFixed(1)} ms</small>{/if}
      </div>
      {#each st.modules as m (m.id)}
        <div class="mod" class:broken={m.status === "broken"}>
          <div class="head">
            <ModIcon data={m.iconData} size={22} />
            <b>{m.name}</b>
            {#if m.version}<small>v{m.version}</small>{/if}
            {#if m.author}<small>by {m.author}</small>{/if}
            <span class="badge {m.status}">{statusText(m)}</span>
            {#if m.status !== "broken"}
              <button class="btn" onclick={() => (m.status === "off" ? window.dispatchEvent(new CustomEvent("ok-enable", { detail: m.id })) : toggle(m))}>
                {m.status === "off" ? "Turn on" : "Turn off"}
              </button>
            {/if}
          </div>
          {#if m.status === "broken"}
            <p class="err">{m.reason}</p>
          {:else}
            {#if m.description}<p class="dim">{m.description}</p>{/if}
            {#if m.permissions.length}
              <ul>
                {#each m.permissions as p}<li class:pending={!p.granted}>{p.text}{p.granted ? "" : " (not approved yet)"}</li>{/each}
              </ul>
            {:else}<p class="dim">No special permissions.</p>{/if}
            {#each m.notices as n}<p class="warn">{n}</p>{/each}
            {#if m.status === "on" && m.needsApproval}
              <p class="warn">An update asks for new permissions. <button class="btn" onclick={() => enable(m)}>Approve</button></p>
            {/if}
          {/if}
        </div>
      {/each}
      {#if st.modules.length === 0}<p class="dim">Nothing here yet. Drop a module folder into the modules folder and press “Reload modules”.</p>{/if}
    {:else if current && current.manifest}
      <h2>{current.name}</h2>
      {#if current.status !== "on"}<p class="dim">Turn this tool on to use it. You can still change its settings.</p>{/if}
      {#each current.manifest.contributes.settings as s (s.key)}
        <label class="field">
          <span>{s.label}</span>
          {#if s.type === "text"}
            <input type="text" value={String(current.settingsValues[s.key] ?? "")} onchange={(e) => setModSetting(current, s.key, e.currentTarget.value)} />
          {:else if s.type === "number"}
            <input type="number" min={s.min} max={s.max} value={Number(current.settingsValues[s.key] ?? 0)} onchange={(e) => setModSetting(current, s.key, Number(e.currentTarget.value))} />
          {:else if s.type === "toggle"}
            <input type="checkbox" checked={current.settingsValues[s.key] === true} onchange={(e) => setModSetting(current, s.key, e.currentTarget.checked)} />
          {:else}
            <select value={String(current.settingsValues[s.key] ?? "")} onchange={(e) => setModSetting(current, s.key, e.currentTarget.value)}>
              {#each s.options ?? [] as o}<option value={o}>{o}</option>{/each}
            </select>
          {/if}
        </label>
      {/each}
    {/if}
  </section>
</div>

<style>
  .wrap {
    display: grid;
    grid-template-columns: 190px 1fr;
    height: 100%;
  }
  aside {
    border-right: 1px solid var(--line);
    padding: 14px 8px;
    overflow: auto;
  }
  aside button {
    display: block;
    width: 100%;
    text-align: left;
    background: transparent;
    border: 0;
    color: var(--text);
    padding: 8px 10px;
    border-radius: 6px;
  }
  aside button:hover {
    background: var(--bg);
  }
  aside button.on {
    background: color-mix(in srgb, var(--primary) 14%, var(--panel));
    color: var(--primary);
    font-weight: 600;
  }
  .sep {
    margin: 14px 10px 4px;
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: var(--dim);
  }
  section {
    padding: 18px 26px;
    overflow: auto;
  }
  h2 {
    margin: 0 0 14px;
    font-size: 20px;
  }
  .field {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 0;
    border-bottom: 1px solid var(--line);
  }
  .field > span {
    width: 240px;
    flex: none;
  }
  code {
    background: var(--bg);
    padding: 2px 6px;
    border-radius: 4px;
    word-break: break-all;
  }
  .dim {
    color: var(--dim);
  }
  .err {
    color: var(--danger);
    margin: 6px 0;
  }
  .warn {
    color: var(--warn);
  }
  .hk {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 9px 0;
    border-bottom: 1px solid var(--line);
  }
  .hk .name {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .hk small,
  .head small {
    color: var(--dim);
  }
  .keybtn {
    min-width: 150px;
    font-family: ui-monospace, Consolas, monospace;
  }
  .keybtn.rec {
    border-color: var(--primary);
    color: var(--primary);
  }
  .full {
    flex-basis: 100%;
    margin: 0;
  }
  .move {
    margin: 10px 0;
    padding: 10px 14px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--bg);
  }
  .radio {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 4px 0;
  }
  .bar {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-bottom: 12px;
  }
  .mod {
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 10px 14px;
    margin-bottom: 10px;
  }
  .mod.broken {
    border-color: color-mix(in srgb, var(--danger) 45%, var(--line));
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .head .btn {
    margin-left: auto;
  }
  .badge {
    font-size: 12px;
    padding: 1px 8px;
    border-radius: 99px;
    border: 1px solid var(--line);
  }
  .badge.on {
    color: var(--ok);
    border-color: var(--ok);
  }
  .badge.broken,
  .badge.unresponsive {
    color: var(--danger);
    border-color: var(--danger);
  }
  ul {
    margin: 4px 0 4px;
    padding-left: 20px;
  }
  li.pending {
    color: var(--warn);
  }
  p {
    margin: 4px 0;
  }
</style>
