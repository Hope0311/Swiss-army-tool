# Build your own OfficeKit module

**OfficeKit 2.0 · module API version 1**

This one file is everything you need to make a new tool ("module") for OfficeKit. You don't need the OfficeKit source code.

---

## For people: how to use this file

1. Open any AI coding agent, such as Claude, ChatGPT, Cursor or Copilot.
2. Give it this whole file, then say what you want in one or two sentences. For example: *"Using this guide, build me an OfficeKit module that counts words and characters in text I paste."*
3. The agent gives you a folder of files. Put that folder in your OfficeKit modules folder:
   - Normal install: `Documents\OfficeKit2\modules\`
   - Portable install: `OfficeKit2-data\modules\` next to the OfficeKit program
   - Or open OfficeKit and go to **Settings → Modules → Open modules folder**.
4. In OfficeKit, go to **Settings → Modules**, press **Reload modules**, then **Turn on**. OfficeKit lists what the tool is asking to do. Press **Allow**.
5. Your tool is now in the sidebar. If something is wrong, it shows as **Broken** with the reason in plain English. Paste that reason back to the agent and it can fix it.
6. Optional double check: open a Command Prompt in the folder where `OfficeKit2.exe` is and run `OfficeKit2.exe --check-module "C:\path\to\my-tool"`. It uses the same rules as OfficeKit and lists anything wrong in plain English.

To update a tool, replace its files, raise the `version` in `module.json`, and turn the module off and on again. To remove a tool, delete its folder.

A module can never break OfficeKit or other modules. Each one runs in its own sealed window, with no internet, and can only do what you approved.

---

## For the AI agent: your instructions

You are building an **OfficeKit module**. OfficeKit is a small, offline Windows desktop toolkit. Think of it like a phone: OfficeKit is the phone, and modules are the apps. A module is **a folder of plain web files** (HTML, CSS and JavaScript). There is no installer and no build step.

### What to deliver

1. A folder named exactly after the module's `id`, containing:
   - `module.json` (the manifest, see below)
   - at least one `.html` page
   - separate `.js` files for all scripts
   - `icon.svg` (a simple 24×24 icon)
   - any libraries the module needs, copied into the folder (no CDNs)
2. A short plain-English note for the person: what the tool does, which permissions it asks for and why, and any hotkey or Quick Search prefix it adds.

### Default approach

- Use **plain HTML and JavaScript with no build step** unless the person asks for something else. Then the folder can be dropped straight in.
- Use `/_sdk/ok.css` for the look, so the tool matches OfficeKit in light and dark mode without any CSS of your own.
- Ask for **as few permissions as possible**. Each one is shown to the person and has to be approved.
- Keep all data in `ok.storage` or `ok.files`. A module's window is closed when it sits idle, so anything held only in variables is lost.
- Call `ok.ready()` once the page has drawn.
- If the person's idea needs something this API can't do (see [What modules can't do](#what-modules-cant-do)), say so plainly and suggest the closest thing that works. Never invent SDK calls or manifest fields. OfficeKit rejects unknown fields, so a made-up one makes the module show as Broken.

---

## 1. Folder layout

```
my-tool/                 ← folder name must equal "id" in module.json
  module.json            ← required
  icon.svg               ← optional, recommended (svg/png/jpg/webp/ico, up to 200 KB)
  index.html             ← main page
  index.js               ← its code (always a separate file)
  popup.html, popup.js   ← optional pop-up window
  headless.html/.js      ← optional hidden page for typed commands
  lib/…                  ← optional bundled libraries, workers, .wasm files
```

All paths inside `module.json` are relative to this folder. They use forward slashes, with no `..`, no `\`, no `:` and no leading `/`.

---

## 2. The manifest: `module.json`

OfficeKit is **strict**. An unknown field, a typo or a wrong value makes the module show as Broken, with the reason.

### Smallest valid manifest

```json
{
  "id": "my-tool",
  "name": "My Tool",
  "version": "0.1.0",
  "api": 1,
  "author": "Your name",
  "description": "What this tool does, in one sentence",
  "icon": "icon.svg",
  "permissions": [],
  "contributes": {
    "pages": [{ "id": "main", "title": "My Tool", "entry": "index.html" }]
  }
}
```

### Top-level fields

| Field | Required | Rules |
| --- | --- | --- |
| `id` | yes | Lowercase letters, digits and `-`, up to 48 characters. Must be unique. **The folder name must equal it.** |
| `name` | yes | 1 to 60 characters. Shown in the sidebar and Settings. |
| `version` | yes | Three numbers, like `1.2.3`. |
| `api` | yes | Always `1`. |
| `author` | no | Up to 80 characters. Shown in the permission prompt. |
| `description` | no | Up to 300 characters. |
| `group` | no | Up to 30 characters. A heading the tool is listed under in the sidebar and on Home, for example `Capture`, `Look up` or `Files` (the built-in tools use these). Tools with the same text sit together. Leave it out to list the tool with the other ungrouped tools. |
| `icon` | no | A file inside the folder. |
| `permissions` | no | A list from the [permissions table](#3-permissions). Listing a permission twice, or an unknown one, is an error. |
| `uses` | no | Data read from another module, as `"module-id/share-id"`, up to 8. Approved like a permission. See [Shared data](#shared-data-between-modules). |
| `contributes` | no | What the module adds to OfficeKit (below). |

### `contributes`

Every `id` here uses lowercase letters, digits and `-`. Ids must be unique within their list.

| Key | Fields | What it does |
| --- | --- | --- |
| `pages` | `id`, `title`, `entry` | A page in the sidebar. `entry` is an `.html` file in the folder. The **first page is the main page**. |
| `commands` | `id`, `title`, `prefix?`, `entry?` | A Quick Search command. Choosing it opens the module and sends a `command` event `{commandId}`. With a `prefix`, it is also a **typed command** (see [recipe C](#c-typed-command-in-quick-search-n-buy-toner)). `entry` is allowed only together with `prefix`. |
| `hotkeys` | `id`, `title`, `default`, `popup?` | A global shortcut such as `"Ctrl+Alt+K"`. With `popup`, it opens that pop-up, which must exist in `popups`. Without it, it opens the module and sends `{commandId: <hotkey id>, source: "hotkey"}`. The person can rebind it in Settings → Hotkeys. |
| `popups` | `id`, `entry`, `width`, `height` | A small window that a hotkey or Quick Search item opens. Width is 120 to 2000 and height is 80 to 2000 (CSS pixels). It closes on Esc, when it loses focus, or when the page calls `ok.ui.close()`. |
| `settings` | `key`, `label`, `type`, `default`, … | Settings that OfficeKit draws for you on the module's Settings page (below). |
| `shares` | `id`, `title`, `fields` | Data this module offers to other modules. See [Shared data](#shared-data-between-modules). Up to 8. |

### Settings types

The setting `key` uses letters, digits, `_` and `-`, up to 40 characters.

| `type` | Extra fields | Value |
| --- | --- | --- |
| `text` | | string |
| `number` | `min`, `max` (optional) | number. `default` must be inside min and max. |
| `toggle` | | `true` / `false` |
| `choice` | `options`: a list of strings. `default` must be one of them. | string |

```json
"settings": [
  { "key": "greeting", "label": "Greeting", "type": "text", "default": "Hello" },
  { "key": "count", "label": "How many", "type": "number", "min": 1, "max": 10, "default": 3 },
  { "key": "loud", "label": "Shout it", "type": "toggle", "default": false },
  { "key": "style", "label": "Style", "type": "choice", "options": ["plain", "fancy"], "default": "plain" }
]
```

### Already taken by built-in modules

Pick something else to avoid clashes:

- **Hotkeys:** `Ctrl+Alt+Space` (Quick Search), `Ctrl+Alt+N` (Notes), `Ctrl+Alt+R` (Reminders), `Ctrl+Alt+D` (To-do), `Ctrl+Alt+T` (Templates), `Ctrl+Alt+C` (Contacts).
  If a hotkey is already taken, OfficeKit tells the person and they can choose another one.
- **Typed-command prefixes:** `n` (Notes), `r` and `t` (Reminders), `td` (To-do).
  If two modules want the same prefix, the module whose id comes first alphabetically keeps it.

---

## 3. Permissions

A module can use a permission only if it is **listed in `module.json` and approved by the person**. OfficeKit checks this on every call. Everything not listed here needs **no permission**: storage, the module's own files, settings, events, toasts, badge, broadcast, `ok.ready`, `ok.done` and `ok.ping`.

| Permission | What the person reads | Unlocks |
| --- | --- | --- |
| `clipboard` | Read and copy text on your clipboard | `ok.clipboard.*` |
| `search` | Add its own items to Quick Search | `ok.search.publish` |
| `files:pick` | Ask you to choose files, then read the ones you choose | `ok.files.pick`, `ok.files.readPicked` |
| `files:save` | Ask you where to save files (or which folder to save them in), then save them there | `ok.files.saveAs`, `ok.files.pickFolder`, `ok.files.saveInto` |
| `notify` | Show Windows notifications | `ok.notify` |
| `schedule` | Show reminders and alerts at times it sets, even when OfficeKit is in the background | `ok.schedule.*` (alerts include a Windows notification, so `notify` isn't needed for them) |
| `email` | Start an email in your email app | `ok.os.email` |

There is **no** network permission.

---

## 4. Rules for pages (the sandbox)

Each page runs in a sealed window with this security policy:

```
default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline';
img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' blob: data:;
connect-src 'self' data: blob:; worker-src 'self' blob:; frame-src 'none'; object-src 'none';
base-uri 'none'; form-action 'none'; sandbox allow-scripts
```

In plain terms:

| ✅ Allowed | ❌ Not allowed |
| --- | --- |
| `<script src="file.js">` from the module folder, including `type="module"` | Inline `<script>…</script>` blocks, `onclick="…"` attributes, `javascript:` links |
| `<style>` blocks and `style="…"` attributes | Anything loaded from the internet: CDNs, web fonts, remote images, `fetch` to a URL |
| `fetch()` of the module's own files (for example a bundled JSON or `.wasm` file) | `eval` / `new Function` (not supported) |
| Web Workers from the module's own files, and WebAssembly | `localStorage`, `sessionStorage`, IndexedDB and cookies. Use `ok.storage` instead. |
| `data:` and `blob:` images, `<canvas>`, `URL.createObjectURL` | `alert()`, `confirm()`, `prompt()`, `window.open()`, `<form>` submit, `<iframe>`, download links. Draw your own confirm UI, and use `ok.files.saveAs` to save files. |

Load the SDK **before** your own script:

```html
<link rel="stylesheet" href="/_sdk/ok.css">
<script src="/_sdk/ok.js"></script>
<script src="index.js"></script>
```

In an ES module you can write `import "/_sdk/ok.js";` instead. This adds a global `ok`. OfficeKit serves `/_sdk/` itself, so don't copy those files into the module.

---

## 5. The SDK (`ok`)

Every call returns a **Promise**. If a call fails, it rejects with `{ code, message }`, where `message` is plain English. For example, `code: "permission-denied"` means the permission wasn't declared or approved. Show `message` to the person with `ok.ui.toast(e.message)`.

### Always available

| Call | What it does |
| --- | --- |
| `ok.ready()` | Tells OfficeKit the page has drawn. Call it once. |
| `ok.ping()` | Round trip to the core. Resolves to the core's clock in ms. |
| `ok.on(name, fn)` → `unsubscribe()` | Listens to an event. Events sent before you listened are kept and delivered when you call `ok.on`. |
| `ok.off(name, fn)` | Stops listening. |
| `ok.storage.get(key)` | The JSON value saved under `key`, or `null`. |
| `ok.storage.set(key, value)` | Saves any JSON value. Saves are atomic. Up to 20 MB per module. |
| `ok.storage.delete(key)` / `ok.storage.keys()` | Removes a key / lists the keys. |
| `ok.files.read(path)` → string | Reads a file in the module's private folder. |
| `ok.files.read(path, {as: "bytes"})` → `Uint8Array` | Reads it as bytes. |
| `ok.files.write(path, data)` | Writes a string, `Uint8Array` or `ArrayBuffer`. Creates folders. Atomic. |
| `ok.files.list(path?)` | Returns `[{name, isDir, size, modified}]`. `modified` is in ms since 1970. |
| `ok.files.delete(path)` | Deletes a file or folder. |
| `ok.files.move(from, to)` | Moves or renames inside the private folder. Never overwrites: fails with code `exists`. |
| `ok.settings.get(key)` | The person's value for one of your `settings`. |
| `ok.ui.toast(text)` | Shows a short message in OfficeKit's status bar. |
| `ok.ui.close()` | Closes the pop-up (when called from a pop-up page). |
| `ok.ui.badge(count)` | Shows a number next to the module in the sidebar (0 hides it, max 999). |
| `ok.broadcast(name, data?)` | Sends an event to this module's **other** open pages and pop-ups. Never reaches other modules. Name: 1–64 characters of letters, digits and `. - _ :`. Data: JSON up to 256 KB. |
| `ok.done()` | A hidden typed-command page is finished. OfficeKit closes it. |

`ok.files.*` paths are relative to the module's **private** folder. They can't reach the person's other files. To read or save the person's own files, use `files:pick` and `files:save`.

### Needs a permission

| Call | Permission | What it does |
| --- | --- | --- |
| `ok.clipboard.writeText(text)` / `ok.clipboard.readText()` | `clipboard` | Writes or reads clipboard text. |
| `ok.clipboard.writeHtml(html, text)` | `clipboard` | Puts formatted text **and** plain text on the clipboard, so pasting into Outlook or Word keeps the formatting. Scripts are removed. Up to 1 MB. |
| `ok.search.publish(items)` | `search` | Replaces this module's Quick Search items. Each item is `{id, title, subtitle?, keywords?, popup?}`, up to 5,000. They are remembered even when the module is closed. |
| `ok.files.pick({multiple?, filters?})` | `files:pick` | Shows the Windows Open dialog. Returns `[{handle, name, size}]`, or `[]` if cancelled. `filters` is `[{name: "Images", extensions: ["png", "jpg"]}]`. |
| `ok.files.readPicked(handle, {as?})` | `files:pick` | Reads a picked file. The default is bytes (`Uint8Array`). Use `{as: "text"}` for a string. The real path is never revealed. |
| `ok.files.saveAs({defaultName?, filters?}, data)` | `files:save` | Shows the Save dialog and writes `data`. Returns `{saved, name?}`. |
| `ok.files.pickFolder()` | `files:save` | Shows the Windows folder dialog. Returns `{handle, name}`, or `null` if cancelled. The module can only **save into** that folder, never read or list it, and never learns the real path. |
| `ok.files.saveInto(folderHandle, name, data)` | `files:save` | Saves `data` as `name` in a folder from `pickFolder`. `name` is one plain file name (no folders, no `.exe`, `.bat`, `.lnk` or other program types). An existing file is **never replaced**: the new one is called `name (2).ext`. Returns `{name}`, the name it really got. Up to 100 MB. Use it to save many results at once (see [recipe E](#e-open-a-file-and-save-a-result)). |
| `ok.notify(title, body?)` | `notify` | Shows a Windows notification. |
| `ok.schedule.set(job)` / `ok.schedule.cancel(id)` / `ok.schedule.list()` | `schedule` | Alerts at set times, even when the module isn't open. See [recipe F](#f-reminders-that-fire-on-time). |
| `ok.os.email(address, {subject?})` | `email` | Opens the email app with a new message to **one plain address**. |
| `ok.share.get("module/share")` | listed in `uses` | Reads rows another module offers. Returns `[]` if that module isn't installed or isn't on. |
| `ok.share.publish(shareId, rows)` | declared in `contributes.shares` | Offers rows to other modules. |

### Events

| Event | Payload | When |
| --- | --- | --- |
| `command` | `{commandId}` from a Quick Search command or hotkey; `{commandId, text, source: "typed"}` from a typed command; `{itemId}` when a published search item is chosen | The person ran something that belongs to this module. If the page wasn't open, OfficeKit opens it and holds the event until you call `ok.on("command", …)`. |
| `settings.changed` | `{key, value}` | The person changed one of your settings. |
| `theme.changed` | `{theme}`: `"system"`, `"light"` or `"dark"` | The theme changed. `ok.css` already follows it, so you only need this if you draw on a canvas. |
| `schedule.action` | `{jobId, actionId}` | The person pressed one of your buttons on one of your alerts. |
| `schedule.fired` | `{jobId}` | One of your jobs went off. Optional: use it to refresh an open page. |
| `share.changed` | `{share}` | Data you read through `uses` was updated. |
| your own names | anything | Sent by `ok.broadcast` from another page of the same module. |

Don't use these reserved names with `ok.broadcast`: `command`, `settings.changed`, `theme.changed`, `schedule.action`, `schedule.fired`, `share.changed`.

---

## 6. Make it look native: `/_sdk/ok.css`

Link `/_sdk/ok.css` and use plain elements. The look follows OfficeKit's light and dark theme automatically.

| Write | Get |
| --- | --- |
| `<button>`, `<button class="primary">`, `class="danger"`, `class="ghost"`, `class="icon"`, `class="chip on"` | Buttons in OfficeKit's style |
| `<input>`, `<input type="search">`, `<textarea>`, `<textarea class="fill">`, `<select>`, `<label class="check"><input type="checkbox"> Text</label>` | Form controls |
| `<div class="toolbar">…</div>` | A title-and-buttons bar |
| `<ul class="list"><li aria-selected="true">…</li></ul>` | A list with hover and a selected row |
| `<div class="empty"><strong>Nothing here yet</strong>Press N to add one</div>` | A centred empty state |
| `<div class="split"><aside class="side">…</aside><section class="detail">…</section></div>` | A list on the left, details on the right |
| `<span class="badge primary">3</span>` (also `success`, `warn`, `danger`) | A small badge |
| `.page`, `.row`, `.col`, `.grow`, `.right`, `.scroll`, `.card`, `.muted`, `.small`, `.ellipsis`, `.prose`, `<kbd>`, `<mark>`, `<code>` | Layout and text helpers |

CSS variables for your own styles: `--ok-bg`, `--ok-panel`, `--ok-panel-2`, `--ok-text`, `--ok-dim`, `--ok-line`, `--ok-primary`, `--ok-danger`, `--ok-success`, `--ok-warn`, `--ok-radius`, `--ok-radius-lg`, `--ok-s1` … `--ok-s5` (spacing), `--ok-font`, `--ok-mono`.

Design habits that match the rest of OfficeKit:
- One obvious main action per screen.
- `Enter` does the obvious thing and `Esc` cancels.
- Clear empty states that say what to do next.
- Plain-English messages.
- Ask before anything destructive, using your own inline "Are you sure?" row (not `confirm()`).

---

## 7. Recipes

### A. Starter module (copy this)

`module.json`

```json
{
  "id": "my-tool",
  "name": "My Tool",
  "version": "0.1.0",
  "api": 1,
  "author": "Your name",
  "description": "What this tool does, in one sentence",
  "icon": "icon.svg",
  "permissions": [],
  "contributes": {
    "pages": [{ "id": "main", "title": "My Tool", "entry": "index.html" }]
  }
}
```

`index.html`

```html
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>My Tool</title>
  <link rel="stylesheet" href="/_sdk/ok.css">
  <script src="/_sdk/ok.js"></script>
</head>
<body>
  <div class="page">
    <h1>My Tool</h1>
    <p>You clicked <b id="n">0</b> times (remembered between sessions).</p>
    <div class="row"><button class="primary" id="go">Click me</button></div>
  </div>
  <script src="index.js"></script>
</body>
</html>
```

`index.js`

```js
(async () => {
  let n = (await ok.storage.get("clicks")) || 0;
  const show = () => (document.getElementById("n").textContent = n);
  show();
  document.getElementById("go").onclick = async () => {
    n += 1;
    show();
    await ok.storage.set("clicks", n);
  };
  ok.ready();
})();
```

`icon.svg`

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#2563eb"/><circle cx="12" cy="12" r="4" fill="#fff"/></svg>
```

### B. A hotkey that opens a small pop-up

```json
"permissions": ["clipboard"],
"contributes": {
  "pages":   [{ "id": "main", "title": "My Tool", "entry": "index.html" }],
  "popups":  [{ "id": "quick", "entry": "popup.html", "width": 420, "height": 240 }],
  "hotkeys": [{ "id": "open-quick", "title": "Open My Tool pop-up", "default": "Ctrl+Alt+K", "popup": "quick" }]
}
```

```js
// popup.js
const box = document.getElementById("t");
box.focus();
box.addEventListener("keydown", async (e) => {
  if (e.key === "Enter" && e.ctrlKey) {
    await ok.clipboard.writeText(box.value);
    await ok.storage.set("last", box.value);
    ok.broadcast("mytool.changed");   // tell an open main page to reload
    ok.ui.toast("Copied");
    ok.ui.close();
  }
});
ok.ready();

// index.js (main page)
ok.on("mytool.changed", async () => render(await ok.storage.get("last")));
```

### C. Typed command in Quick Search ("n buy toner")

The person types `wc hello world` in Quick Search and presses Enter. The command runs in a hidden page with no window.

```json
"contributes": {
  "pages":    [{ "id": "main", "title": "Word Count", "entry": "index.html" }],
  "commands": [{ "id": "count", "title": "Count words", "prefix": "wc", "entry": "headless.html" }]
}
```

```html
<!-- headless.html -->
<!doctype html><html><head><meta charset="utf-8"><script src="/_sdk/ok.js"></script></head>
<body><script src="headless.js"></script></body></html>
```

```js
// headless.js
ok.on("command", async ({ commandId, text }) => {
  try {
    if (commandId === "count" && text) {
      const words = text.trim().split(/\s+/).length;
      await ok.ui.toast(`${words} words`);
    }
  } finally {
    ok.done();   // always: OfficeKit closes the page (and closes it anyway after 10 seconds)
  }
});
```

Prefix rules: 1 to 3 lowercase letters. Keep the hidden page tiny so it starts fast.

### D. Quick Search items that open something

```js
// needs "search"
await ok.search.publish(items.map((x) => ({
  id: x.id, title: x.name, subtitle: x.group, keywords: [x.tag],
  // popup: "quick",   // optional: open this pop-up instead of the main page
})));

ok.on("command", async ({ itemId }) => {
  if (itemId) { await loadData(); select(itemId); }
});
```

Publish again every time the data changes. Each call replaces the whole list.

### E. Open a file and save a result

```js
// needs "files:pick" and "files:save"
const [f] = await ok.files.pick({ filters: [{ name: "Text", extensions: ["txt", "csv"] }] });
if (!f) return;                                    // cancelled
const text = await ok.files.readPicked(f.handle, { as: "text" });
const result = text.toUpperCase();
const { saved, name } = await ok.files.saveAs(
  { defaultName: f.name.replace(/(\.\w+)?$/, "_upper$1"), filters: [{ name: "Text", extensions: ["txt"] }] },
  result,
);
if (saved) ok.ui.toast(`Saved ${name}`);
```

To save **many** results (a batch), ask for a folder once and save each file into it:

```js
// needs "files:save"
const folder = await ok.files.pickFolder();
if (!folder) return;                               // cancelled
for (const r of results) {
  const { name } = await ok.files.saveInto(folder.handle, r.name, r.bytes);
}
ok.ui.toast(`Saved ${results.length} files in ${folder.name}`);
```

For binary files (images, PDFs), `readPicked` returns a `Uint8Array` by default. Process it with a bundled library or a canvas, and pass a `Uint8Array` to `saveAs`. Do heavy work in a Web Worker (`new Worker("worker.js")`) so the page stays responsive.

### F. Reminders that fire on time

The clock lives in OfficeKit, so alerts go off even when the module is closed.

```js
// needs "schedule"
await ok.schedule.set({
  id: "water",                        // your own id. The same id replaces the old job.
  at: Date.now() + 60 * 60 * 1000,    // ms since 1970
  repeat: "none",                     // none | daily | weekdays | weekly | monthly | yearly
  title: "Drink some water",          // plain text only
  body: "Optional second line",
  actions: [{ id: "done", label: "Done" }],   // up to 3 buttons; ids can't be "snooze" or "dismiss"
  snooze: [10, 60],                   // OfficeKit shows "Snooze 10 min" / "Snooze 1 hour"
});
ok.on("schedule.action", async ({ jobId, actionId }) => {
  /* the person pressed Done */
  ok.done();
});
```

Limits:
- Up to 500 jobs per module.
- Title up to 200 characters, body up to 1,000, button labels up to 24.

If none of your pages is open when a button is pressed, OfficeKit starts a hidden page (the first typed command's `entry`, otherwise your main page) and sends it the `schedule.action` event. That's why the handler calls `ok.done()`.

### Shared data between modules

One module **offers** data and another **uses** it. The person approves the link.

```json
// provider's module.json
"contributes": { "shares": [{ "id": "people", "title": "names and emails", "fields": ["name", "email"] }] }

// consumer's module.json
"uses": ["contacts/people"]
```

```js
await ok.share.publish("people", rows);                 // provider: [{name, email}, …], after every change
const people = await ok.share.get("contacts/people");   // consumer: [] if the provider isn't there
ok.on("share.changed", reload);
```

Limits:
- `fields`: up to 12, each made of lowercase letters, digits and `_`.
- Values are cut to text of 300 characters.
- Up to 20,000 rows.
- `title` (up to 100 characters) completes the sentence "Read … from Contacts" in the permission prompt.

The built-in **Contacts** module offers `contacts/people` with the fields `name`, `company` and `email`.

### Using a library

Download the library's built browser file (for example `lib/papaparse.min.js` or `lib/pdf-lib.min.js`), put it in the folder, and load it with `<script src="lib/…">` before your own script. For WebAssembly, load the `.wasm` from the module folder with `fetch`. For workers, use `new Worker("lib/worker.js")`.

### Using a framework (optional)

Svelte, React or Vue work if the **built output** follows the rules in section 4: separate `.js` files (no inline scripts), relative asset paths (Vite: `base: "./"`), no network, and no `localStorage`. Put `module.json` and `icon.svg` in the framework's `public/` folder so they are copied into the build. The **built folder** is the module, not the source project.

---

## 8. Behaviour to design for

- **Idle unload.** A page that has been out of sight for a while (10 minutes by default) is closed, and comes back fresh when opened. Save as you go.
- **Pop-ups and pages are separate windows** and don't share variables. Share through `ok.storage` or `ok.files`, and use `ok.broadcast` as a "go and look" signal.
- **Watchdog.** OfficeKit checks every 2 seconds that the page is responsive. If it hangs for 5 seconds (an endless loop, say), the person is asked whether to close it or wait. Put long work in a Web Worker.
- **Updates.** Raise `version`. If the new version asks for more permissions, the person is asked again.
- **Data location.** Storage and files live in `Documents\OfficeKit2\data\<id>\`. The person can back it up. Deleting the module folder doesn't delete this data.

## What modules can't do

Say so honestly if the person's idea needs one of these:

- Use the internet (no web requests, APIs or online services).
- Read the person's files without them picking each file in a dialog. A folder chosen with `ok.files.pickFolder()` can be saved into, but never read or listed. There's no folder watching.
- Run programs, open other apps (except starting an email), or control other windows.
- Read other modules' data, except through an approved share.
- Run native code, `.exe` files or `.dll` files. A module is web files only, and WebAssembly is fine.

---

## 9. Checklist before you hand it over

- [ ] Folder name equals `id`. The `id` uses lowercase letters, digits and `-` only.
- [ ] `module.json` has `id`, `name`, `version` (x.y.z) and `api: 1`, and **no fields beyond those in this guide**. Every field and id has the right type and length.
- [ ] Every `entry` and the `icon` file exist, with paths relative to the folder.
- [ ] Every hotkey with `popup` points at a real pop-up id.
- [ ] Every `ok.*` call that needs a permission has that permission listed, and nothing extra is listed.
- [ ] `/_sdk/ok.js` is loaded before your script on **every** page, including pop-ups and hidden pages.
- [ ] No inline `<script>`, no `onclick="…"`, no `javascript:`, no `eval`.
- [ ] No URLs to the internet anywhere: scripts, fonts, images, CSS `@import`, `fetch`.
- [ ] No `localStorage`, `alert`, `confirm`, `prompt` or `window.open`.
- [ ] `ok.ready()` is called on each visible page. `ok.done()` is called in every hidden typed-command handler, in a `finally` block.
- [ ] Errors from `ok.*` are caught and shown with `ok.ui.toast(e.message)`.
- [ ] Hotkeys and prefixes don't reuse the taken ones listed in section 2.
- [ ] A short note for the person: what it does, the permissions and why, and its hotkey and prefix.
