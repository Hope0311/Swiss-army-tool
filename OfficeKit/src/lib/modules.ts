// Registry of optional modules and sub-features. Metadata only: no components or heavy imports live here,
// so adding a module costs nothing at start-up (page code is lazy-loaded by the main window on first visit,
// and a disabled module's code is never fetched at all).

export interface ModuleDef { key: string; label: string; blurb: string; parent?: string }

export const MODULES: ModuleDef[] = [
  { key: "pdf", label: "PDF tools", blurb: "Merge, split, organise, convert and shrink PDFs" },
  { key: "pdf.merge", label: "Merge", blurb: "Combine PDFs into one", parent: "pdf" },
  { key: "pdf.organise", label: "Organise pages", blurb: "Reorder, rotate and delete pages", parent: "pdf" },
  { key: "pdf.split", label: "Split / extract", blurb: "Pull pages out into new files", parent: "pdf" },
  { key: "pdf.images2pdf", label: "Pictures to PDF", blurb: "Turn pictures into a PDF", parent: "pdf" },
  { key: "pdf.pdf2images", label: "PDF to pictures", blurb: "Save pages as PNG or JPG", parent: "pdf" },
  { key: "pdf.pdf2excel", label: "PDF to Excel", blurb: "Pull tables and text into a spreadsheet", parent: "pdf" },
  { key: "pdf.reduce", label: "Reduce size", blurb: "Make a PDF smaller", parent: "pdf" },
  { key: "images", label: "Images", blurb: "Convert and resize pictures" },
  { key: "notes", label: "Notes", blurb: "Quick notes in Markdown" },
  { key: "templates", label: "Templates", blurb: "Reusable replies you can paste anywhere" },
  { key: "contacts", label: "Contacts", blurb: "A simple address book" },
  { key: "reminders", label: "Reminders & Timers", blurb: "Reminders, countdowns and stopwatches" },
  { key: "files", label: "Files", blurb: "Pinned folders, tidy-up and bulk rename" },
];

/** Disabled keys are stored (not enabled ones), so new modules are on by default and old settings files keep working. */
export const isOn = (disabled: readonly string[] | undefined, key: string): boolean => {
  if (!disabled?.length) return true;
  if (disabled.includes(key)) return false;
  const parent = MODULES.find((m) => m.key === key)?.parent;
  return !parent || !disabled.includes(parent);
};
