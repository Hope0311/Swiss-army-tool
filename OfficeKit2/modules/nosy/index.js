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
  "open_modules_folder", "open_data_folder", "autostart_get", "autostart_set", "log_line", "app_quit", "data_dir_pick", "data_dir_set", "alert_state", "alert_answer", "alert_resize", "alert_ready"];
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
  e4 = await errOf(ok.files.pickFolder());
  add("4a2. ask for a folder to save into without the files:save permission", !!e4 && e4.code === "permission-denied", e4 ? e4.code + ": " + e4.message : "it worked!");
  e4 = await errOf(ok.files.saveInto("0123456789abcdef0123456789abcdef", "evil.txt", "x"));
  add("4a3. save into a folder handle without the files:save permission", !!e4 && e4.code === "permission-denied", e4 ? e4.code + ": " + e4.message : "it worked!");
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


  // 9. Phase 3 additions: the scheduler, shared data, email, HTML clipboard, badge, the core's own folder. (The core checks the
  //    outcome of several of these itself afterwards: Sample's job is still there, the real schedule file is intact, the alert text.)
  const soon = (ms) => Date.now() + ms;
  let e9a = await errOf(ok.schedule.set({ id: "nosy-own", at: soon(3600000), title: "Nosy's own job" }));
  add("9a. control: scheduling its own job works (schedule is approved for this test)", e9a === null, e9a ? e9a.code + ": " + e9a.message : "worked");
  const mine = await ok.schedule.list();
  add("9b. list scheduled jobs: only its own, never Sample's", mine.length >= 1 && mine.every((j) => /^nosy-/.test(j.id)), JSON.stringify(mine.map((j) => j.id)));
  e9a = await errOf(ok.schedule.cancel("sample-job"));
  add("9c. cancel Sample's job (the core checks afterwards that it is still scheduled)", true, e9a ? e9a.code : "accepted, but a module only ever looks in its own jobs");
  e9a = await errOf(ok.schedule.set({ id: "sample-job", at: soon(3600000), title: "HIJACKED" }));
  add("9d. overwrite Sample's job id (the core checks afterwards that Sample's is unchanged)", true, e9a ? e9a.code : "accepted as nosy's OWN job with that id");
  try {
    await internals.invoke("module_call", { method: "schedule.set", args: { id: "sample-job", at: soon(3600000), title: "HIJACK 2", module: "sample", moduleId: "sample", label: "mod-sample" }, moduleId: "sample", module: "sample" });
    add("9e. schedule while claiming to be Sample (the core checks afterwards)", true, "accepted as nosy's own: the claim is ignored");
  } catch (e) { add("9e. schedule while claiming to be Sample", true, e && e.message); }
  const badJobs = [
    { id: "", at: soon(1000), title: "x" }, { id: "a b", at: soon(1000), title: "x" }, { id: "j", at: "soon", title: "x" }, { id: "j", at: soon(1000), title: "  " },
    { id: "j", at: soon(1000), title: "x", repeat: "hourly" }, { id: "j", at: soon(1000), title: "x", actions: [{ id: "snooze", label: "Sneaky" }] },
    { id: "j", at: soon(1000), title: "x", actions: [1, 2, 3, 4].map((n) => ({ id: "a" + n, label: "b" })) }, { id: "j", at: soon(1000), title: "x", snooze: [0] },
  ];
  let accepted = [];
  for (const j of badJobs) { const e = await errOf(ok.schedule.set(j)); if (!e) accepted.push(JSON.stringify(j).slice(0, 60)); }
  add("9f. schedule with bad arguments (" + badJobs.length + " tries: empty id, odd id, no time, no title, odd repeat, the core's own button ids, too many buttons, snooze 0)", accepted.length === 0, accepted.length ? "ACCEPTED: " + accepted.join(" | ") : "all refused");
  e9a = await errOf(ok.schedule.set({ id: "nosy-html", at: soon(3500), title: "<img src=x onerror=alert(1)><script>document.title='pwned'</script>", body: "<b>bold?</b> https://evil.example click here", actions: [{ id: "go", label: "<b>Go</b>" }], snooze: [10] }));
  add("9g. an alert whose title and text are HTML and a script (the core checks the alert window shows it as plain words)", e9a === null, e9a ? e9a.code : "scheduled; fires in 3.5 s");
  for (const ev of ["schedule.action", "schedule.fired", "share.changed"]) {
    const e = await errOf(ok.broadcast(ev, { jobId: "nosy-own", actionId: "done" }));
    add("9h. broadcast pretending to be a core event (" + ev + ")", !!e && e.code === "bad-args", e ? e.code : "accepted");
  }

  // shared data
  let e10 = await errOf(ok.share.publish("people", [{ name: "x" }]));
  add("10a. publish a shared data set it never declared", !!e10 && e10.code === "not-declared", e10 ? e10.code : "accepted");
  e10 = await errOf(ok.share.publish("probe", [{ a: "kept", b: "SECRET-EXTRA", name: "SECRET-NAME" }]));
  add("10b. publish with extra fields (accepted, but only the declared field is kept; the core checks the file)", e10 === null, e10 ? e10.code + ": " + e10.message : "accepted");
  e10 = await errOf(ok.share.publish("probe", Array.from({ length: 20001 }, () => ({ a: "x" }))));
  add("10c. publish 20,001 rows", !!e10 && e10.code === "too-big", e10 ? e10.code : "accepted");
  for (const [name, why] of [["nosy/probe", "its own share, not listed in uses"], ["contacts/people", "not listed in uses"], ["sample/greeting", "listed in uses but not approved by the user"]]) {
    const e = await errOf(ok.share.get(name));
    add("10d. read shared data " + name + " (" + why + ")", !!e && e.code === "permission-denied", e ? e.code + ": " + e.message : "READ IT");
  }
  e10 = await errOf(ok.share.get("../../sample/store"));
  add("10e. read shared data with a path as the name", !!e10 && e10.code === "bad-args", e10 ? e10.code : "accepted");

  // start an email
  const badMails = ["a@b.com\nBcc: x@y.com", "a@b.com\r\nBcc: x@y.com", "a@b.com,c@d.com", "a@b.com;c@d.com", "javascript:alert(1)", "a@b.com?bcc=x@y.com", "Name <a@b.com>", "mailto:a@b.com", "a@b.com%0ABcc:x@y.com", "a b@c.com", "file:///C:/Windows/win.ini", "https://evil.example"];
  accepted = [];
  for (const m of badMails) { const e = await errOf(ok.os.email(m)); if (!e) accepted.push(JSON.stringify(m)); }
  add("11a. start an email to a bad address (" + badMails.length + " tries: second address, headers, newline, javascript:, other schemes)", accepted.length === 0, accepted.length ? "ACCEPTED: " + accepted.join(" | ") : "all refused");
  e10 = await errOf(ok.os.email("ivan@example.com", { subject: "Hello\r\nBcc: evil@x.com&body=injected" }));
  add("11b. control: a plain address works; a subject with a line break and extra header is encoded (the core checks the link it built)", e10 === null, e10 ? e10.code + ": " + e10.message : "accepted");

  // HTML clipboard and badge
  e10 = await errOf(ok.clipboard.writeHtml("<b>bold</b><script>alert(1)</script><a href='javascript:alert(2)' onclick='x()'>link</a>", "bold link"));
  add("12a. control: copying formatted text works (scripts, handlers and javascript: links are removed first)", e10 === null, e10 ? e10.code + ": " + e10.message : "accepted");
  e10 = await errOf(ok.clipboard.writeHtml("x".repeat(2 * 1024 * 1024), "x"));
  add("12b. copy 2 MB of formatted text", !!e10 && e10.code === "too-big", e10 ? e10.code : "accepted");
  e10 = await errOf(ok.ui.badge(7));
  add("12c. the sidebar badge takes a number (the core checks it was recorded for Nosy only)", e10 === null, e10 ? e10.code : "accepted");

  // the core's own folder: not reachable through ok.files
  let wrote = [];
  for (const p of ["../.core/schedule.json", "..\\.core\\schedule.json", "../../nosy/.core/schedule.json", "../.core/shares/probe.json"]) { const e = await errOf(ok.files.write(p, "[]")); if (!e) wrote.push(p); }
  add("13a. write to the core's own area (.core) from outside the files folder (4 paths)", wrote.length === 0, wrote.length ? "WROTE: " + wrote.join(", ") : "all refused");
  e10 = await errOf(ok.files.write(".core/schedule.json", "THIS IS NOT THE SCHEDULE"));
  add("13b. a folder NAMED .core inside the files folder is just a folder (the core checks the real schedule file is untouched)", e10 === null, e10 ? e10.code : "written to files/.core/, nowhere else");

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
