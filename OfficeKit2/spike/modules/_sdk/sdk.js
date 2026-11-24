// OfficeKit module SDK (spike). Wraps postMessage into promises.
(function () {
  var n = 0, pending = {}, handlers = [];
  window.addEventListener("message", function (ev) {
    if (ev.source !== parent) return;
    var d = ev.data;
    if (!d || d.ok !== 1) return;
    if (d.kind === "reply") {
      var p = pending[d.id];
      if (!p) return;
      delete pending[d.id];
      if (d.error) p.reject(new Error(d.error)); else p.resolve(d.result);
    } else if (d.kind === "cmd") {
      handlers.forEach(function (h) { h(d.cmd); });
    }
  });
  window.ok = {
    call: function (method, args) {
      return new Promise(function (resolve, reject) {
        var id = ++n;
        pending[id] = { resolve: resolve, reject: reject };
        parent.postMessage({ ok: 1, kind: "call", id: id, method: method, args: args || {} }, "*");
      });
    },
    ready: function () { parent.postMessage({ ok: 1, kind: "ready" }, "*"); },
    onCommand: function (h) { handlers.push(h); },
    log: function (msg) { return window.ok.call("spike.log", { msg: msg }); },
  };
})();
