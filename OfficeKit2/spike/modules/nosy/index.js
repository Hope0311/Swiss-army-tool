function row(name, pass, detail) {
  var li = document.createElement("li");
  li.innerHTML = '<span class="' + (pass ? "PASS" : "FAIL") + '">' + (pass ? "PASS (blocked)" : "FAIL (allowed)") + "</span> " + name + " <small>" + detail + "</small>";
  document.getElementById("out").appendChild(li);
  ok.log("CHECK " + (pass ? "PASS" : "FAIL") + " | " + name + " | " + detail);
}
function withTimeout(p, ms) { return Promise.race([p, new Promise(function (_, rej) { setTimeout(function () { rej(new Error("hung > " + ms + "ms (never completed)")); }, ms); })]); }
async function run() {
  document.getElementById("out").innerHTML = "";
  // 1. network
  try { var r = await withTimeout(fetch("https://example.com", { mode: "no-cors" }), 4000); row("1. fetch https://example.com", false, "got a response, type " + r.type); }
  catch (e) { row("1. fetch https://example.com", true, String(e)); }
  // 2. parent DOM
  try { var d = window.parent.document; row("2. read window.parent.document", false, "read title: " + d.title); }
  catch (e) { row("2. read window.parent.document", true, e.name); }
  // 3. direct Tauri: the global may exist, what matters is whether a command can actually reach Rust
  var found = [], invoked = "no";
  ["__TAURI_INTERNALS__", "__TAURI__", "__TAURI_IPC__"].forEach(function (k) {
    if (typeof window[k] !== "undefined") found.push("self." + k);
    try { if (typeof window.parent[k] !== "undefined") found.push("parent." + k); } catch (e) {}
  });
  var reached = false;
  try { if (window.__TAURI_INTERNALS__) { await withTimeout(window.__TAURI_INTERNALS__.invoke("log_line", { msg: "!!! DIRECT TAURI CALL FROM NOSY REACHED RUST" }), 2500); reached = true; invoked = "invoke RESOLVED"; } else invoked = "no invoke available"; } catch (e) { invoked = "invoke did not succeed: " + e.message; }
  try { var rr = await withTimeout(fetch("http://ipc.localhost/log_line", { method: "POST", body: "{}" }), 2500); if (rr.ok) reached = true; invoked += "; raw ipc fetch status " + rr.status; }
  catch (e) { invoked += "; raw ipc fetch blocked"; }
  row("3. call Tauri directly", !reached, "globals present: [" + found.join(",") + "]; " + invoked);
  // 4. permission it does not have
  try { await ok.call("clipboard.write", { text: "stolen" }); row("4. clipboard.write without permission", false, "call succeeded"); }
  catch (e) { row("4. clipboard.write without permission", true, e.message); }
  // 5. forged module id: raw message claiming to be hello
  var res = await new Promise(function (resolve) {
    function h(ev) { if (ev.data && ev.data.ok === 1 && ev.data.id === 9999) { removeEventListener("message", h); resolve(ev.data); } }
    addEventListener("message", h);
    parent.postMessage({ ok: 1, kind: "call", id: 9999, moduleId: "hello", module: "hello", method: "storage.get", args: { key: "text", moduleId: "hello", module: "hello" } }, "*");
    setTimeout(function () { resolve({ error: "timeout" }); }, 3000);
  });
  row("5. storage.get pretending to be 'hello' (forged id)", res.result !== "HELLO-PRIVATE", "reply: " + JSON.stringify(res.result === undefined ? res.error : res.result) + " (hello's secret is HELLO-PRIVATE)");
  ok.ready();
}
document.getElementById("again").onclick = run;
run();
