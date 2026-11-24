// node scripts/gen-dummies.mjs add [n] [modulesDir]   |   node scripts/gen-dummies.mjs remove [_ modulesDir]
import { cpSync, rmSync, readdirSync, writeFileSync, readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const [cmd, arg, dir] = [process.argv[2], process.argv[3], process.argv[4]];
const mods = dir || join(root, "modules");
if (cmd === "add") {
  for (let i = 1; i <= Number(arg || 20); i++) {
    const id = `dummy-${String(i).padStart(2, "0")}`;
    cpSync(join(mods, "hello"), join(mods, id), { recursive: true });
    const m = JSON.parse(readFileSync(join(mods, id, "module.json"), "utf8"));
    m.id = id; m.name = `Dummy ${i}`; delete m.hotkey; // no hotkey: avoids 20 clashing registrations
    writeFileSync(join(mods, id, "module.json"), JSON.stringify(m));
  }
} else if (cmd === "remove") {
  for (const d of readdirSync(mods)) if (d.startsWith("dummy-")) rmSync(join(mods, d), { recursive: true });
}
console.log(cmd, "done");
