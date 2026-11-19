<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, joinPath, fmtSize, type DirEntry } from "../../lib/ipc";
  import { db } from "../../lib/data.svelte";
  import { toast, fail } from "../../lib/ui.svelte";
  import { baseName } from "../../lib/ipc";
  import { defaultRenameOptions, renamePreview } from "../../lib/fileOps";

  let { onchanged }: { onchanged: () => void } = $props();

  let folder = $state("");
  let files = $state<DirEntry[]>([]);
  let picked = $state<Record<string, boolean>>({});
  let opts = $state({ ...defaultRenameOptions(), addDate: { enabled: false, date: new Date().toISOString().slice(0, 10), position: "prefix" as const } });
  let busy = $state(false);


  async function load(f: string) {
    folder = f;
    try {
      files = (await api.listDir(f)).filter((e) => !e.isDir);
      picked = Object.fromEntries(files.map((x) => [x.name, true]));
    } catch (e) { fail(e); }
  }
  async function pick() {
    const p = await open({ directory: true, title: "Folder with the files to rename" });
    if (typeof p === "string") load(p);
  }

  const chosen = $derived(files.filter((f) => picked[f.name]).map((f) => f.name));
  const plan = $derived(renamePreview(chosen, opts, files.map((f) => f.name)));
  const changes = $derived(plan.filter((p) => p.changed));
  const problems = $derived(changes.filter((p) => p.problem).length);

  async function apply() {
    busy = true;
    try {
      const n = await api.applyMoves(`Rename ${changes.length} files`, changes.map((c) => ({ from: joinPath(folder, c.from), to: joinPath(folder, c.to) })));
      toast(`Renamed ${n} files.`, { action: { label: "Undo", run: () => api.undoMoves().then((m) => { toast(m); onchanged(); load(folder); }).catch(fail) } });
      onchanged();
      await load(folder);
      opts = { ...defaultRenameOptions(), addDate: opts.addDate };
    } catch (e) { fail(e); } finally { busy = false; }
  }
  const all = (v: boolean) => (picked = Object.fromEntries(files.map((x) => [x.name, v])));
</script>

<div class="wrapr">
  <div class="card col opts scroll">
    <div class="row"><button onclick={pick}>{folder ? "Change folder…" : "Choose a folder…"}</button></div>
    <div class="row wrap">{#each db.pins.folders as f}<button class="chip" class:on={folder === f} onclick={() => load(f)}>{baseName(f)}</button>{/each}</div>

    <h3>Find &amp; replace</h3>
    <div class="row"><input type="text" placeholder="Find" bind:value={opts.find} /><input type="text" placeholder="Replace with" bind:value={opts.replace} /></div>
    <label class="check"><input type="checkbox" bind:checked={opts.useRegex} /> Advanced pattern (regular expression)</label>

    <h3>Add text</h3>
    <div class="row"><input type="text" placeholder="Before the name" bind:value={opts.prefix} /><input type="text" placeholder="After the name" bind:value={opts.suffix} /></div>

    <h3>Capital letters</h3>
    <select bind:value={opts.caseMode}>
      <option value="none">Leave as is</option><option value="lower">all lower case</option><option value="upper">ALL UPPER CASE</option><option value="title">Title Case</option>
    </select>

    <h3>Numbering</h3>
    <label class="check"><input type="checkbox" bind:checked={opts.numbering.enabled} /> Number the files</label>
    {#if opts.numbering.enabled}
      <div class="row wrap">
        <label class="field">Start at<input type="number" min="0" bind:value={opts.numbering.start} /></label>
        <label class="field">Digits<input type="number" min="1" max="6" bind:value={opts.numbering.digits} /></label>
        <label class="field">Position<select bind:value={opts.numbering.position}><option value="suffix">At the end</option><option value="prefix">At the start</option></select></label>
      </div>
    {/if}

    <h3>Date</h3>
    <label class="check"><input type="checkbox" bind:checked={opts.addDate.enabled} /> Add a date</label>
    {#if opts.addDate.enabled}
      <div class="row wrap">
        <input type="text" bind:value={opts.addDate.date} style="width:140px" />
        <select bind:value={opts.addDate.position} style="width:auto"><option value="prefix">At the start</option><option value="suffix">At the end</option></select>
      </div>
    {/if}
  </div>

  <div class="card col prev">
    {#if !folder}
      <div class="empty"><strong>Rename many files at once</strong>Choose a folder, set your rules on the left, and watch the new names appear here before anything changes.</div>
    {:else}
      <div class="row">
        <strong>{chosen.length} of {files.length} files selected</strong>
        <button class="ghost" onclick={() => all(true)}>All</button><button class="ghost" onclick={() => all(false)}>None</button>
      </div>
      <div class="scroll grow">
        <table>
          <thead><tr><th></th><th>Current name</th><th>New name</th></tr></thead>
          <tbody>
            {#each files as f (f.name)}
              {@const p = plan.find((x) => x.from === f.name)}
              <tr class:dim={!picked[f.name]}>
                <td style="width:28px"><input type="checkbox" bind:checked={picked[f.name]} /></td>
                <td class="ellipsis" title={fmtSize(f.size)}>{f.name}</td>
                <td class:bad={p?.problem} class:chg={p?.changed && !p?.problem}>
                  {#if p?.changed}{p.to}{#if p.problem} <span class="badge bad">{p.problem}</span>{/if}{:else}<span class="muted">same name</span>{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <div class="row">
        <button class="primary" disabled={!changes.length || problems > 0 || busy} onclick={apply}>Rename {changes.length} file{changes.length === 1 ? "" : "s"}</button>
        {#if problems}<span class="small" style="color:var(--danger)">Fix {problems} problem{problems === 1 ? "" : "s"} first.</span>{:else}<span class="muted small">You can undo this afterwards.</span>{/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .wrapr { flex: 1; min-height: 0; display: grid; grid-template-columns: 340px minmax(0, 1fr); gap: var(--s-4); }
  .opts { gap: 8px; min-height: 0; }
  .prev { min-height: 0; }
  .grow { flex: 1; min-height: 0; }
  tr.dim { opacity: 0.45; }
  td.chg { color: var(--accent); }
  td.bad { color: var(--danger); }
  td { max-width: 320px; }
</style>
