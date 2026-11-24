var $ = function (i) { return document.getElementById(i); };
if (location.search.indexOf("popup=1") >= 0) $("mode").textContent = "(popup view)";
async function ping() { var t = performance.now(); await ok.call("ping"); return performance.now() - t; }
$("ping").onclick = async function () { $("pingout").textContent = (await ping()).toFixed(2) + " ms round trip"; };
$("save").onclick = async function () { await ok.call("storage.set", { key: "text", value: $("txt").value }); $("stout").textContent = "saved"; };
$("load").onclick = async function () { var v = await ok.call("storage.get", { key: "text" }); $("stout").textContent = "loaded: " + v; if (v) $("txt").value = v; };
$("copy").onclick = async function () {
  try { await ok.call("clipboard.write", { text: "hello from module" }); $("cpout").textContent = "copied (allowed)"; }
  catch (e) { $("cpout").textContent = "refused: " + e.message; }
};
ok.onCommand(async function (c) {
  if (c === "bench-ping") {
    await ping(); var a = [];
    for (var i = 0; i < 100; i++) a.push(await ping());
    a.sort(function (x, y) { return x - y; });
    ok.log("PING x100: min " + a[0].toFixed(2) + " median " + a[50].toFixed(2) + " p95 " + a[95].toFixed(2) + " max " + a[99].toFixed(2) + " ms");
  } else if (c === "ping-once") {
    ok.log("PING while another module is frozen: " + (await ping()).toFixed(2) + " ms");
  }
});
// seed a value other modules must never be able to read (used by nosy's forged-id test)
ok.call("storage.set", { key: "text", value: "HELLO-PRIVATE" }).then(function () { ok.ready(); });
