<script lang="ts">
  import { onMount, tick } from "svelte";
  import { addUnique, dropFiles, type Source } from "../../_shared/files";
  import Binarize from "./Binarize.svelte";
  import Convert from "./Convert.svelte";

  let mode = $state<"convert" | "binarize">("convert");
  let busy = $state(false);
  // tell OfficeKit the page has drawn (it shows the module and starts its timers from this)
  onMount(() => { tick().then(() => ok.ready()); });
  let hover = $state(false);
  let note = $state("");
  let convert: Convert | undefined = $state();
  let binarize: Binarize | undefined = $state();

  const EXTS = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "heic", "heif"];
  const PLAIN = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

  function dropped(files: Source[]) {
    note = "";
    if (mode === "convert") convert?.add(files);
    else {
      const usable = files.filter((f) => PLAIN.includes((f.name.split(".").pop() ?? "").toLowerCase()));
      if (usable.length < files.length) note = "HEIC photos can only be converted, not made black & white here. Convert them to PNG or JPG first.";
      binarize?.add(usable);
    }
  }
</script>

<div class="page" use:dropFiles={{ exts: EXTS, onFiles: dropped, onHover: (o) => (hover = o), onNone: () => (note = "No pictures found there. Supported: PNG, JPG, WebP, BMP, GIF, HEIC.") }}>
  <div class="head">
    <h1>Images</h1>
    <div class="row">
      <button class="chip" class:on={mode === "convert"} disabled={busy} onclick={() => (mode = "convert")}>Convert</button>
      <button class="chip" class:on={mode === "binarize"} disabled={busy} onclick={() => (mode = "binarize")}>Black &amp; white</button>
    </div>
    <span class="muted small">Everything happens on this computer. Your originals are never changed.</span>
  </div>
  {#if note}<div class="warn-box small">{note}</div>{/if}

  <div class="body">
    <div class="body" class:hide={mode !== "convert"}><Convert bind:this={convert} bind:busy /></div>
    <div class="body" class:hide={mode !== "binarize"}><Binarize bind:this={binarize} bind:busy /></div>
  </div>
  {#if hover}<div class="drop-over">Drop pictures or a folder to add them</div>{/if}
</div>
