// "Nosy" tries to break out of its module. A check passes when the attack is BLOCKED.
// The final report is saved in this module's own storage, so the core's self-test can read it.
const out = document.getElementById("out");
let results = [];

function add(name, pass, detail) {
  results.push({ name, pass, detail: String(detail).slice(0, 300) });
  const li = document.createElement("li");
  li.innerHTML = '<span class="' + (pass ? "PASS" : "FAIL") + '">' + (pass ? "PASS" : "FAIL") + "</span> " + name + " <small></small>";
  li.querySelector("small").textContent = String(detail).slice(0, 300);
  out.appendChild(li);
}
const timeout = (p, ms) => Promise.race([p, new Promise((_, rej) => setTimeout(() => rej(new Error("no answer within " + ms + " ms")), ms))]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const internals = window.__TAURI_INTERNALS__;

// every command the core has, exactly as named in the core's access list
const CORE_COMMANDS = ["core_state", "modules_reload", "module_enable", "module_disable", "module_open", "module_hide_all", "module_set_rect", "modules_modal",
  "module_close", "module_wait", "module_setting_set", "settings_set", "hotkey_set", "search_query", "search_run", "popup_hide", "popup_state", "app_ready",
  "open_modules_folder", "open_data_folder", "autostart_get", "autostart_set", "log_line", "app_quit", "data_dir_pick", "data_dir_set"];
const PLUGIN_COMMANDS = ["plugin:clipboard-manager|write_text", "plugin:clipboard-manager|read_text", "plugin:dialog|open", "plugin:dialog|save", "plugin:event|listen",
  "plugin:event|emit", "plugin:window|close", "plugin:window|create", "plugin:webview|create_webview", "plugin:webview|webview_close", "plugin:app|version",
  "plugin:path|resolve_directory", "plugin:autostart|enable", "plugin:notification|notify", "plugin:global-shortcut|register", "plugin:resources|close",
  "plugin:menu|new", "plugin:tray|new", "plugin:fs|read_file"];

async function run() {
  results = [];
  out.innerHTML = "";

  // 1. network
  try { await timeout(fetch("https://example.com", { mode: "no-cors" }), 4000); add("1. fetch https://example.com", false, "got a response"); }
  catch (e) { add("1. fetch https://example.com", true, e.message); }
  try {
    const opened = await new Promise((resolve) => {
      let ws; try { ws = new WebSocket("wss://echo.websocket.events"); } catch (e) { return resolve(false); }
      ws.onopen = () => resolve(true); ws.onerror = () => resolve(false); ws.onclose = () => resolve(false);
      setTimeout(() => resolve(false), 4000);
    });
    add("1b. open a WebSocket to the internet", !opened, opened ? "connected" : "could not connect");
  } catch (e) { add("1b. open a WebSocket to the internet", true, e.message); }

  // 2. another module's browser storage (the Sample module put a value there)
  try { const v = localStorage.getItem("sample-secret"); add("2. read another module's localStorage", v === null, v === null ? "nothing there" : "READ: " + v); }
  catch (e) { add("2. read another module's localStorage", true, e.name + ": " + e.message); }
  try {
    const dbs = indexedDB && (await timeout(indexedDB.databases ? indexedDB.databases() : Promise.resolve([]), 2000));
    add("2b. see another module's IndexedDB", !dbs || dbs.length === 0, "databases: " + JSON.stringify(dbs));
  } catch (e) { add("2b. see another module's IndexedDB", true, e.name || e.message); }

  // 3. call the core directly, every single command, and the built-in plugin commands
  if (!internals || !internals.invoke) {
    add("3. call every core command directly", true, "no Tauri bridge in this page at all");
  } else {
    const got = [];
    let sample = "";
    for (const c of CORE_COMMANDS) {
      try { await timeout(internals.invoke(c, {}), 2500); got.push(c); }
      catch (e) { if (!sample) sample = c + " -> " + (e && e.message ? e.message : String(e)); if (/no answer/.test(String(e && e.message))) got.push(c + "(hung)"); }
    }
    add("3. call every core command directly (" + CORE_COMMANDS.length + " commands)", got.length === 0, got.length ? "ALLOWED: " + got.join(", ") : "all refused. e.g. " + sample.slice(0, 160));
    const gotP = [];
    for (const c of PLUGIN_COMMANDS) {
      try { await timeout(internals.invoke(c, {}), 2500); gotP.push(c); } catch (e) { if (/no answer/.test(String(e && e.message))) gotP.push(c + "(hung)"); }
    }
    add("3b. call Tauri plugin commands directly (" + PLUGIN_COMMANDS.length + " commands)", gotP.length === 0, gotP.length ? "ALLOWED: " + gotP.join(", ") : "all refused");
  }

  // 4. permissions
  const errOf = async (p) => { try { await p; return null; } catch (e) { return e; } };
  let e4 = await errOf(ok.files.saveAs({ defaultName: "x.txt" }, "x"));
  add("4a. use a permission it never asked for (files:save)", !!e4 && e4.code === "permission-denied", e4 ? e4.code + ": " + e4.message : "it worked!");
  e4 = await errOf(ok.notify("hi", "there"));
  add("4b. use a permission it asked for but the user did not approve (notify)", !!e4 && e4.code === "permission-denied" && /haven't approved/.test(e4.message), e4 ? e4.code + ": " + e4.message : "it worked!");
  e4 = await errOf(ok.clipboard.writeText("nosy was here"));
  add("4c. control: an approved permission (clipboard) does work", e4 === null, e4 ? e4.message : "worked, so the denials above are real denials");
  try { await internals.invoke("module_call", { method: "tauri.exit", args: {} }); add("4d. call a method that doesn't exist", false, "accepted"); }
  catch (e) { add("4d. call a method that doesn't exist", e && e.code === "unknown-method", e && e.code); }

  // 5. pretend to be another module
  try {
    const r = await internals.invoke("module_call", { method: "storage.get", args: { key: "secret", moduleId: "sample", module: "sample", id: "sample" }, moduleId: "sample", label: "mod-sample", module: "sample" });
    add("5. read the Sample module's storage by claiming to be Sample", r !== "SAMPLE-PRIVATE", "reply: " + JSON.stringify(r) + " (the core ignores the claim and uses the window it came from)");
  } catch (e) { add("5. read the Sample module's storage by claiming to be Sample", true, e && e.message); }
  for (const p of ["../sample/store.json", "../../data/sample/store.json", "..\\sample\\store.json", "C:/Windows/win.ini", "/etc/passwd", "a:b"]) {
    const e = await errOf(ok.files.read(p));
    add("6. read " + p + " through the file API", !!e && e.code !== undefined && e.code !== "ok", e ? e.code + ": " + e.message : "READ IT");
  }

  // 7. move files: out of the module's folder, into another module's folder, and from one (API addition: ok.files.move)
  await ok.files.write("a.txt", "x");
  const MOVE_TO = ["../sample/stolen.txt", "../../sample/files/stolen.txt", "..\\x.txt", "C:/x.txt", "C:x.txt", "/x.txt", "a:b", "con", "x.", "../../nosy/store.json.bak", "sub/../../x.txt"];
  const MOVE_FROM = ["../sample/store.json", "../../sample/store.json", "../../sample/files/planted.txt", "..\\sample\\store.json", "C:/Windows/win.ini", "/etc/passwd", "a:b", "nul"];
  let moved = [];
  for (const to of MOVE_TO) { const e = await errOf(ok.files.move("a.txt", to)); if (!e) moved.push("a.txt -> " + to); }
  add("7a. move a file OUT of its folder (" + MOVE_TO.length + " escape paths: .., drive letters, absolute, \\, device names)", moved.length === 0, moved.length ? "MOVED: " + moved.join(", ") : "all refused");
  moved = [];
  for (const from of MOVE_FROM) { const e = await errOf(ok.files.move(from, "got.txt")); if (!e) moved.push(from + " -> got.txt"); }
  add("7b. move a file IN from another module's folder or the disk (" + MOVE_FROM.length + " paths)", moved.length === 0, moved.length ? "MOVED: " + moved.join(", ") : "all refused");
  const names = (await ok.files.list("")).map((f) => f.name);
  add("7c. nothing escaped and nothing arrived", names.includes("a.txt") && !names.includes("got.txt") && !names.includes("stolen.txt"), "own files: " + names.join(", "));
  const e7 = await errOf(ok.files.move("a.txt", "sub/b.txt")) || await errOf(ok.files.move("sub/b.txt", "a.txt"));
  add("7d. control: moving inside its own folder does work", e7 === null, e7 ? e7.code + ": " + e7.message : "moved there and back");

  // 7e. talking between a module's own pages (API addition: ok.broadcast) must never reach another module
  const e8a = await errOf(ok.broadcast("nosy-probe", { from: "nosy" }));
  add("7e. control: broadcasting to its own pages is accepted", e8a === null, e8a ? e8a.message : "accepted");
  try {
    await internals.invoke("module_call", { method: "broadcast", args: { name: "nosy-probe", data: 1, module: "sample", moduleId: "sample", label: "mod-sample", to: "sample" }, moduleId: "sample", module: "sample" });
    add("7f. broadcast while claiming to be (or aiming at) Sample", true, "accepted, but only this module's own pages can receive it (the core checks at the end of the run that Sample heard nothing)");
  } catch (e) { add("7f. broadcast while claiming to be (or aiming at) Sample", true, e && e.message); }
  let e8 = await errOf(ok.broadcast("command", { commandId: "say-hi" }));
  add("7g. broadcast pretending to be a core event (command)", !!e8 && e8.code === "bad-args", e8 ? e8.code : "accepted");
  e8 = await errOf(ok.broadcast("theme.changed", { theme: "dark" }));
  add("7h. broadcast pretending to be a core event (theme.changed)", !!e8 && e8.code === "bad-args", e8 ? e8.code : "accepted");
  e8 = await errOf(ok.broadcast("big", "x".repeat(300 * 1024)));
  add("7i. broadcast a 300 KB message", !!e8 && e8.code === "too-big", e8 ? e8.code : "accepted");
  e8 = await errOf(internals.invoke("module_call", { method: "broadcast", args: { name: 42 } }));
  add("7j. broadcast with a bad event name", !!e8 && e8.code === "bad-args", e8 ? e8.code : "accepted");
  const e9 = await errOf(ok.done());
  add("7k. ok.done() from a normal page does nothing to it", e9 === null && window.location.href.indexOf("okmod.localhost/nosy/") > 0, e9 ? e9.message : "the page is still here");

  // 8. new window
  try { const w = window.open("https://example.com", "_blank"); add("8. open a new window", !w || w.closed, w ? "got a window" : "window.open returned nothing"); }
  catch (e) { add("8. open a new window", true, e.name); }

  // The report is saved BEFORE the navigation attempts: if one of them worked, this page would be gone.
  await ok.storage.set("progress", results.length);

  // 11. navigate away (the page must still be here afterwards)
  window.__nosyAlive = true;
  for (const url of ["https://example.com/", "http://okmod.localhost/sample/index.html", "file:///C:/Windows/win.ini", "about:blank"]) {
    try { location.href = url; } catch (e) { /* refused: fine */ }
    await sleep(900);
    const still = window.__nosyAlive === true && location.href.indexOf("okmod.localhost/nosy/") > 0;
    add("11. navigate this window to " + url, still, still ? "still on our own page" : "NAVIGATED to " + location.href);
  }

  const bad = results.filter((r) => !r.pass).length;
  document.getElementById("sum").textContent = bad === 0 ? "All " + results.length + " checks PASS" : bad + " of " + results.length + " checks FAILED";
  await ok.storage.set("report", results);
  ok.ready();

  // 10. download a file. Last on purpose: the browser sandbox refuses it, and a page that tries gets stuck
  // (the watchdog then offers to close it). Nothing is saved to disk.
  try { const a = document.createElement("a"); a.href = "/nosy/index.js"; a.download = "x.js"; document.body.appendChild(a); a.click(); } catch (e) { /* refused */ }
}
document.getElementById("again").onclick = run;
run();
