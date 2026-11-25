// The Sample module: one example of every contribution and every SDK call.
const out = document.getElementById("out");
const text = document.getElementById("text");
const log = (m) => { out.textContent = m + "\n" + out.textContent; };
const show = (label, fn) => async () => {
  try { log(label + ": " + JSON.stringify(await fn())); }
  catch (e) { log(label + " FAILED: " + (e.message || e)); }
};

// A private value other modules must never be able to read (the "nosy" module tries).
try { localStorage.setItem("sample-secret", "SAMPLE-PRIVATE"); } catch (e) { /* the sandbox may forbid it, which is fine */ }
ok.storage.set("secret", "SAMPLE-PRIVATE");

document.getElementById("copy").onclick = show("copy", () => ok.clipboard.writeText(text.value));
document.getElementById("paste").onclick = show("clipboard", () => ok.clipboard.readText());
document.getElementById("store").onclick = show("storage.set", () => ok.storage.set("note", text.value));
document.getElementById("load").onclick = show("storage.get", async () => ({ note: await ok.storage.get("note"), keys: await ok.storage.keys() }));
document.getElementById("fwrite").onclick = show("files.write", () => ok.files.write("notes/hello.txt", text.value));
document.getElementById("fread").onclick = show("files.read", async () => ({ text: await ok.files.read("notes/hello.txt"), list: await ok.files.list("notes") }));
document.getElementById("pick").onclick = show("files.pick", async () => {
  const picked = await ok.files.pick({ filters: [{ name: "Text", extensions: ["txt", "md"] }] });
  if (!picked.length) return "cancelled";
  const bytes = await ok.files.readPicked(picked[0].handle, { as: "bytes" });
  return { name: picked[0].name, size: picked[0].size, firstBytes: Array.from(bytes.slice(0, 8)) };
});
document.getElementById("save").onclick = show("files.saveAs", () => ok.files.saveAs({ defaultName: "sample.txt", filters: [{ name: "Text", extensions: ["txt"] }] }, text.value));
document.getElementById("notify").onclick = show("notify", () => ok.notify("Sample", text.value));
document.getElementById("toast").onclick = show("ui.toast", () => ok.ui.toast("Hello from Sample"));
document.getElementById("settings").onclick = show("settings", async () => ({
  greeting: await ok.settings.get("greeting"), count: await ok.settings.get("count"),
  loud: await ok.settings.get("loud"), style: await ok.settings.get("style"),
}));
const publish = show("search.publish", () => ok.search.publish(
  Array.from({ length: 5 }, (_, i) => ({ id: "item-" + i, title: "Sample item " + (i + 1), subtitle: "Published by Sample", keywords: ["demo", "example"] }))));
document.getElementById("publish").onclick = publish;

// Commands from Quick Search, from hotkeys, and from the core's self-test
ok.on("command", async (c) => {
  if (c.commandId === "say-hi") {
    const greeting = await ok.settings.get("greeting");
    const loud = await ok.settings.get("loud");
    ok.ui.toast(loud ? String(greeting).toUpperCase() + "!" : greeting);
    log("command say-hi");
  } else if (c.itemId) {
    log("opened item " + c.itemId);
  } else if (c.commandId === "heartbeat") {
    ok.storage.set("alive", Date.now());
  } else if (c.commandId === "bench") {
    const times = [];
    for (let i = 0; i < 200; i++) { const t = performance.now(); await ok.ping(); times.push(performance.now() - t); }
    times.sort((a, b) => a - b);
    ok.storage.set("bench", { n: times.length, min: +times[0].toFixed(2), p50: +times[100].toFixed(2), p95: +times[190].toFixed(2), max: +times[199].toFixed(2) });
  } else {
    log("command " + JSON.stringify(c));
  }
});
ok.on("settings.changed", (c) => log("settings changed: " + JSON.stringify(c)));
// The self-test broadcasts "nosy-probe" from the nosy module: Sample must NOT hear it (broadcast only reaches the sender's own pages),
// and the core sends it here once on purpose to prove this listener works.
ok.on("nosy-probe", (p) => ok.storage.set("probe", p));

publish();
ok.ready();
