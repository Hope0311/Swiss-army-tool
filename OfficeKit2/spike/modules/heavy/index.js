const out = document.getElementById("o");
const t0 = performance.now();
const pdfjs = await import("./pdf.mjs");
let note = "pdf.js " + pdfjs.version + " imported in " + (performance.now() - t0).toFixed(0) + " ms";
try {
  pdfjs.GlobalWorkerOptions.workerSrc = new URL("./pdf.worker.mjs", import.meta.url).href;
  const pdf = "%PDF-1.1\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]>>endobj\ntrailer<</Root 1 0 R/Size 4>>\n%%EOF";
  const t1 = performance.now();
  const doc = await pdfjs.getDocument({ data: new TextEncoder().encode(pdf), isEvalSupported: false }).promise;
  note += "\nparsed tiny PDF (" + doc.numPages + " page) in " + (performance.now() - t1).toFixed(0) + " ms";
} catch (e) { note += "\nparse step failed: " + e; }
out.textContent = note;
ok.log("HEAVY " + note.replace(/\n/g, " | "));
ok.ready();
