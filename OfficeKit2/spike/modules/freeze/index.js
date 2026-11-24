function spin(ms) { var end = ms ? performance.now() + ms : Infinity; while (performance.now() < end) {} }
document.getElementById("go").onclick = function () { document.getElementById("s").textContent = "looping..."; setTimeout(function () { spin(0); }, 30); };
ok.onCommand(function (c) {
  if (c === "freeze-8s") setTimeout(function () { spin(8000); }, 30);
  if (c === "freeze-endless") setTimeout(function () { spin(0); }, 30);
});
ok.ready();
