(async () => {
  let n = (await ok.storage.get("clicks")) || 0;
  const show = () => (document.getElementById("n").textContent = n);
  show();
  document.getElementById("go").onclick = async () => {
    n += 1;
    show();
    await ok.storage.set("clicks", n);
  };
  ok.ready(); // tell OfficeKit the page has drawn
})();
