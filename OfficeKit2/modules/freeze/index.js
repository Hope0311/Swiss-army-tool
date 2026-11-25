function spin() { for (;;) { /* never returns */ } }
document.getElementById("go").onclick = () => { document.getElementById("s").textContent = "looping..."; setTimeout(spin, 30); };
ok.on("command", (c) => { if (c.commandId === "freeze") setTimeout(spin, 30); });
ok.ready();
