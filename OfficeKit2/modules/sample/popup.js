document.getElementById("go").onclick = async () => {
  await ok.clipboard.writeText(document.getElementById("t").value);
  ok.ui.toast("Copied from the Sample pop-up");
  ok.ui.close();
};
document.getElementById("t").focus();
ok.ready();
