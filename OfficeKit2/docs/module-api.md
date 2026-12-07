# OfficeKit module API (version 1)

A **module** is a tool that plugs into OfficeKit 2.0. It is a folder of ordinary web files: no program, no installer. OfficeKit reads the folder's `module.json`, adds the tool to the sidebar, Quick Search, hotkeys and Settings, and loads the tool's page only when someone opens it.

Every module runs in its own isolated window: it has **no internet**, can't see other modules or the OfficeKit program, and can only do what its manifest asks for **and** the user approved.

## Try a module in 30 seconds

1. Copy `OfficeKit2/templates/module-basic/` to the modules folder and rename the copy so the **folder name equals the `id`** in `module.json` (for example `my-tool`).
   - The modules folder is `Documents\OfficeKit2\modules\` (or `OfficeKit2-data\modules\` next to the program in portable mode). **Settings → Modules → Open modules folder** opens it.
   - In a development build the repo's `OfficeKit2/modules/` folder is also read.
2. In OfficeKit open **Settings → Modules** and press **Reload modules**. Your module appears in the list. (The list also refreshes whenever Settings opens.)
3. Press **Turn on**. OfficeKit shows what the module asks for; press **Allow**.
4. Click the module in the sidebar. After editing files, close and reopen the tool (or switch it off and on) to load the changes. (In a development build of OfficeKit this happens by itself: see [Development builds reload for you](#development-builds-reload-for-you).)

Want Svelte and TypeScript instead of plain files? See [Build a module with Svelte](#build-a-module-with-svelte).

A module with a mistake never breaks OfficeKit. It shows as **Broken** in Settings with the reason in plain English.

## The manifest: `module.json`

```json
{
  "id": "sample",
  "name": "Sample",
  "version": "0.1.0",
  "api": 1,
  "author": "Ivan",
  "description": "Shows every way a module can plug in",
  "icon": "icon.svg",
  "permissions": ["clipboard", "search"],
  "contributes": {
    "pages":    [{ "id": "main", "title": "Sample", "entry": "index.html" }],
    "commands": [{ "id": "say-hi", "title": "Sample: say hi" }],
    "hotkeys":  [{ "id": "quick", "title": "Open Sample pop-up", "default": "Ctrl+Alt+S", "popup": "quick" }],
    "popups":   [{ "id": "quick", "entry": "popup.html", "width": 420, "height": 260 }],
    "settings": [
      { "key": "greeting", "label": "Greeting", "type": "text", "default": "Hello" },
      { "key": "count", "label": "How many", "type": "number", "min": 1, "max": 10, "default": 3 },
      { "key": "loud", "label": "Shout it", "type": "toggle", "default": false },
      { "key": "style", "label": "Style", "type": "choice", "options": ["plain", "fancy"], "default": "plain" }
    ]
  }
}
```

OfficeKit is strict: a field it doesn't know is an error (so typos get caught), and a wrong value is an error.

| Field | Required | Rules |
| --- | --- | --- |
| `id` | yes | Lowercase letters, digits and `-`, up to 48 characters. Unique. **The folder name must equal it.** |
| `name` | yes | 1 to 60 characters. Shown in the sidebar and Settings. |
| `version` | yes | Three numbers, like `1.2.3`. |
| `api` | yes | `1`. Newer values show "needs a newer OfficeKit". |
| `author` | no | Up to 80 characters. Shown in the permission prompt. |
| `description` | no | Up to 300 characters. |
| `group` | no | Up to 30 characters. A heading to file the tool under in the sidebar and on Home, for example `Capture` or `Files`. Tools with the same text sit together (headings are sorted A to Z). Leave it out and the tool is listed with the other ungrouped tools. OfficeKit has no built-in list of groups. |
| `icon` | no | A file inside the folder (for example `icon.svg`). |
| `permissions` | no | A list from the table below. An unknown permission makes the module Broken. |
| `uses` | no | Data you read from another module, as `"module-id/share-id"` (up to 8). The user approves each one like a permission. See "Shared data between modules". |
| `contributes` | no | What the module adds (below). |

### `contributes`

| Key | Fields | What it does |
| --- | --- | --- |
| `pages` | `id`, `title`, `entry` | A page in the sidebar. `entry` is an `.html` file inside the folder. The first page is the module's main page. |
| `commands` | `id`, `title`, `prefix?`, `entry?` | A Quick Search command. Running it opens the module and sends it a `command` event: `{commandId}`. With a `prefix` it is also a **typed command** (see below). |
| `hotkeys` | `id`, `title`, `default`, `popup?` | A global shortcut, like `Ctrl+Alt+S`. With `popup`, it opens that pop-up. Without, it opens the module and sends `{commandId: <hotkey id>, source: "hotkey"}`. Users can rebind it in Settings → Hotkeys. |
| `popups` | `id`, `entry`, `width`, `height` | A small window shown by a hotkey. Width 120 to 2000, height 80 to 2000 (CSS pixels). It closes when it loses focus, on Esc, or when the page calls `ok.ui.close()`. |
| `settings` | `key`, `label`, `type`, `default`, ... | Settings that OfficeKit draws for you on the module's Settings page. See below. |

All ids (pages, commands, hotkeys, popups) use lowercase letters, digits and `-`.

### Typed commands ("n buy toner")

Give a command a `prefix` of 1 to 3 lowercase letters and the user can type the prefix, a space and some text in Quick Search:

```json
"commands": [{ "id": "new-note", "title": "New note", "prefix": "n", "entry": "headless.html" }]
```

Typing `n buy toner` shows **New note: buy toner** at the top of the results. Pressing Enter runs the command **without opening any window**: OfficeKit starts a hidden page (`entry`, or the module's first page if you leave it out), sends it a `command` event `{commandId, text, source: "typed"}`, and closes the page when it calls **`ok.done()`**. A hidden run that hasn't finished after **10 seconds** is closed by OfficeKit.

- Prefixes must be unique. If two modules ask for the same one, the module that comes first (alphabetical by id) keeps it and the other module's prefix is ignored, with a note under its name in **Settings → Modules**. Two commands of one module can't share a prefix (that is a manifest error).
- The hidden page is an ordinary page of your module: it loads `/_sdk/ok.js`, uses `ok.storage`, `ok.files`, `ok.broadcast` and so on. It is never shown. Keep it small (a single `.js` file) so it starts fast.
- The same command, chosen normally from the list (no text), opens the module as usual and sends `{commandId}`.

### Settings

| `type` | Extra fields | Value |
| --- | --- | --- |
| `text` | | string |
| `number` | `min`, `max` | number (kept inside min and max) |
| `toggle` | | true / false |
| `choice` | `options` (a list of strings; `default` must be one of them) | string |

Read a value with `await ok.settings.get("greeting")`; get told about changes with `ok.on("settings.changed", ({key, value}) => ...)`.

## Permissions

A module can use a permission only if it is **declared in `module.json`** and **approved by the user**. OfficeKit checks this inside the program each time, so a module can't skip it. The first time a module is turned on (and again when an update asks for more), OfficeKit shows these words:

| Permission | What the user reads | Unlocks |
| --- | --- | --- |
| `clipboard` | Read and copy text on your clipboard | `ok.clipboard.*` |
| `search` | Add its own items to Quick Search | `ok.search.publish` |
| `files:pick` | Ask you to choose files, then read the ones you choose | `ok.files.pick`, `ok.files.readPicked` |
| `files:save` | Ask you where to save files (or which folder to save them in), then save them there | `ok.files.saveAs`, `ok.files.pickFolder`, `ok.files.saveInto` |
| `notify` | Show Windows notifications | `ok.notify` |
| `schedule` | Show reminders and alerts at times it sets, even when OfficeKit is in the background | `ok.schedule.*`. Also lets OfficeKit show a Windows notification for the alert (so `notify` is implied for alerts, and you don't need to ask for it). |
| `email` | Start an email in your email app | `ok.os.email` |
| *each `uses` entry* | Read names, companies and emails from Contacts (the wording comes from the other module's `title`) | `ok.share.get` for exactly that `module/share` |

Storage, the module's own files, settings, events, toasts and `ok.ready` need no permission.

## Writing the page

Pages are normal HTML and JavaScript. Two rules come from the isolation:

- **Put scripts in separate `.js` files.** Inline `<script>` blocks are not allowed (and avoid `eval`: the browser does not reliably block it, but it is not supported).
- **No network.** `fetch` can only read the module's own files. Ship what you need inside the folder.

Include the SDK first. OfficeKit serves it, so it always matches the program:

```html
<script src="/_sdk/ok.js"></script>
<script src="index.js"></script>
```

(or in a script module: `import "/_sdk/ok.js";`). It adds the global `ok`.

Every call returns a promise. A failure rejects with `{ code, message }` where `message` is plain English, for example `{ code: "permission-denied", message: "You haven't approved the “notify” permission for this module yet." }`.

## The SDK, API version 1

| Call | Permission | What it does |
| --- | --- | --- |
| `ok.storage.get(key)` | none | Value saved under `key` (any JSON), or `null`. |
| `ok.storage.set(key, value)` | none | Saves JSON. Writes are atomic and batched. Up to 20 MB per module. |
| `ok.storage.delete(key)` | none | Removes a key. |
| `ok.storage.keys()` | none | List of keys. |
| `ok.files.read(path, {as})` | none | Reads a file in the module's own folder. `as` is `"text"` (default) or `"bytes"` (a `Uint8Array`). |
| `ok.files.write(path, data)` | none | Writes a string or `Uint8Array`. Creates folders. Atomic. |
| `ok.files.list(path?)` | none | `[{name, isDir, size, modified}]`. `modified` is milliseconds since 1970, so `new Date(modified)` works. |
| `ok.files.delete(path)` | none | Deletes a file or folder. |
| `ok.files.move(from, to)` | none | Moves or renames inside the module's own folder (for example into a `.trash` folder and back). Creates the target's folders. The move is a single rename, so it is atomic. It never replaces an existing file (the error code is `exists`). Both paths go through the same checks as every other file call, so you can't move anything out of, or into, the folder. |
| `ok.settings.get(key)` | none | The user's value for one of your settings. |
| `ok.on(name, fn)` / `ok.off(name, fn)` | none | Listen to events (below). `ok.on` returns an "unsubscribe" function. |
| `ok.clipboard.writeText(text)` / `readText()` | `clipboard` | Clipboard text. |
| `ok.search.publish(items)` | `search` | Replaces this module's Quick Search items. Each is `{id, title, subtitle?, keywords?}`; at most 5,000. They are remembered, so Quick Search finds them before the module is opened. |
| `ok.files.pick({multiple?, filters?})` | `files:pick` | Shows the Windows open dialog. Returns `[{handle, name, size}]` (empty if cancelled). `filters` is `[{name, extensions: ["txt"]}]`. |
| `ok.files.readPicked(handle, {as})` | `files:pick` | Reads a file the user picked. The module never learns the real path, and a handle only works for the module that received it. |
| `ok.files.saveAs({defaultName?, filters?}, data)` | `files:save` | Shows the save dialog, then writes `data`. Returns `{saved, name?}`. |
| `ok.files.pickFolder()` | `files:save` | Shows the Windows folder dialog. Returns `{handle, name}`, or `null` if cancelled. The module never learns the real path. It can only **save into** the folder, never read or list it. |
| `ok.files.saveInto(folderHandle, name, data)` | `files:save` | Saves `data` in a folder the person chose. `name` must be one plain file name (no folders; no `.exe`, `.bat`, `.lnk` and other program types). A file that is already there is **never replaced**: the new one is called `name (2).ext`. Returns `{name}`, the name it really got. Up to 100 MB. |
| `ok.notify(title, body?)` | `notify` | A Windows notification. |
| `ok.schedule.set(job)` / `cancel(id)` / `list()` | `schedule` | Alerts at a time you choose, kept by OfficeKit itself (they fire when your module isn't open). See "Alerts that fire on time". |
| `ok.clipboard.writeHtml(html, text)` | `clipboard` | Puts formatted text **and** plain text on the clipboard, so pasting into Outlook or Word keeps the formatting. `<script>`, event handlers (`onclick=…`) and `javascript:` links are removed first. Up to 1 MB. |
| `ok.os.email(address, {subject?})` | `email` | Opens the person's email app with a new message to **one plain address**. A second address, a name, a line break, extra headers or any other kind of link is refused (`bad-args`). The subject is cut to 200 characters and encoded. |
| `ok.share.publish(share, rows)` / `ok.share.get("module/share")` | see below | Data one module offers another. See "Shared data between modules". |
| `ok.ui.badge(count)` | none | A number next to this module's entry in the sidebar (0 removes it; up to 999). |
| `ok.broadcast(name, data?)` | none | Sends an event to this module's **other** open pages and pop-ups. It can never reach another module: OfficeKit decides who "this module" is from the window the call came from. See "Talking between a module's own pages". |
| `ok.done()` | none | A typed command that ran in a hidden page has finished; OfficeKit closes the page. Does nothing in a normal page. |
| `ok.ui.toast(text)` | none | A short message in OfficeKit's status bar. |
| `ok.ui.close()` | none | Closes the pop-up (when called from a pop-up page). Pop-ups also close on Esc. |
| `ok.ready()` | none | Tell OfficeKit the page has drawn (used for timing and the watchdog). Call it once when your UI is up. |
| `ok.ping()` | none | Round trip to the core. Handy for testing. |

**Dropped files.** A page can take files dropped on it with the browser's own `dragover` / `drop` events (`event.dataTransfer.files`, and `webkitGetAsEntry()` for whole folders). It gets the file *contents* as `File` objects and never a path. Call `event.preventDefault()` on `dragover` and `drop`. `modules-src/_shared/files.ts` has a ready-made `dropFiles` action and `Source` type (picked or dropped files behind one `read()`); `modules-src/_shared/output.ts` has the "save one file / save many into a folder" helpers.

Paths for `ok.files.*` are relative to the module's own folder (`Documents\OfficeKit2\data\<id>\files\`). `..`, backslashes, drive letters (`C:`), absolute paths, Windows device names (`con`, `nul`...) and links that lead outside are all refused.

### Events

OfficeKit sends events only to the module's own windows:

| Event | Payload | When |
| --- | --- | --- |
| `command` | `{commandId}` from a Quick Search command or hotkey, or `{itemId}` for a published item | The user ran something that belongs to this module. If the page is still loading, the event waits and arrives as soon as you call `ok.on("command", ...)`. |
| `settings.changed` | `{key, value}` | The user changed one of the module's settings. |
| `theme.changed` | `{theme}` (`"system"`, `"light"` or `"dark"`) | The user changed the theme in Settings → General. The SDK already updates `<html data-theme>` for you; listen only if you draw something yourself (a canvas, say). |
| `schedule.action` | `{jobId, actionId}` | The person pressed one of **your** buttons on one of your alerts. If none of your pages is open, OfficeKit starts a hidden page of yours (the first typed command's `entry`, else your first page) and gives it the event, then the page should call `ok.done()`. |
| `schedule.fired` | `{jobId}` (and `{jobId, missed: true, next}` after a grouped "you missed…" alert was dismissed) | A job fired. Optional: only to refresh an open page. |
| `share.changed` | `{share: "module/share"}` | Data you read with `uses` was republished. |
| *your own names* | whatever you sent | Events sent by `ok.broadcast` from another page of the same module. |

#### The `command` event

`{commandId}` from a Quick Search command or hotkey, `{commandId, text, source: "typed"}` from a typed command (in a hidden page, see above), or `{itemId}` when the user picks one of the items you published with `ok.search.publish`.

**Opening an item works even when the module isn't open.** If the module has no page open (it was never opened, or it was closed because it sat idle), OfficeKit opens its main page first and holds the `command` event until the page has said hello. Your code just needs to call `ok.on("command", ...)`: the event arrives as soon as you do, even if you register after your own data has loaded. Load your data, then open the item. Notes does exactly this: it keeps the requested file name, finishes loading, then selects the note.

OfficeKit also pings every open module window every 2 seconds. The SDK answers automatically. If a module stops answering for 5 seconds (for example an endless loop), the user is asked whether to close it or wait. The rest of OfficeKit keeps working either way.

### Talking between a module's own pages

A module can have a main page, a pop-up and a hidden typed-command page open at once. They are separate windows, so they don't share variables. Use `ok.storage` / `ok.files` for the data and **`ok.broadcast`** to tell the others it changed:

```js
// in the pop-up, after saving a file
await ok.files.write("note.md", text);
ok.broadcast("notes.changed", { files: ["note.md"] });

// in the main page
ok.on("notes.changed", ({ files }) => reload(files));
```

Rules: the name is 1 to 64 letters, digits, `.`, `-`, `_` or `:`, and can't be one OfficeKit sends itself (`command`, `settings.changed`, `theme.changed`). The data is JSON up to 256 KB. The sender doesn't get its own message. A page that isn't open simply misses it (so always keep the truth in storage or files, and treat the event as "go and look").

### Alerts that fire on time (`ok.schedule`, permission `schedule`)

Reminders and timers must go off even when your module isn't open, the main window is closed to the tray, or OfficeKit unloaded your pages for being idle. So the **clock lives in OfficeKit**, not in your page.

```js
await ok.schedule.set({
  id: "r:42",                       // yours alone: another module's "r:42" is a different job
  at: Date.now() + 20 * 60 * 1000,  // milliseconds since 1970
  repeat: "none",                   // none | daily | weekdays | weekly | monthly | yearly (calendar maths in local time)
  title: "Call Ahmad",              // plain text
  body: "About the quote",          // optional, plain text
  actions: [{ id: "done", label: "Done" }],  // up to 3 buttons
  snooze: [10, 60],                 // minutes: OfficeKit shows "Snooze 10 min" and "Snooze 1 hour" and does the snoozing itself
});
ok.on("schedule.action", ({ jobId, actionId }) => { /* the person pressed Done */ });
await ok.schedule.list();    // your own jobs only
await ok.schedule.cancel("r:42");
```

- Jobs are saved by OfficeKit in `data\<id>\.core\schedule.json`, **outside** the folder `ok.files` can reach, so a bug (or an attack) in a module can't corrupt or read the schedule. A job with the same `id` is replaced. Up to 500 jobs per module.
- One timer sleeps until the next job is due (it checks at most every 30 seconds, to notice a PC that was asleep). It never polls every second.
- When a job is due OfficeKit shows **its own alert window**, always on top near the tray corner: your icon and name, the title and body, your buttons, the snooze buttons and **Dismiss**. Several alerts stack. It also sends a Windows notification, so a missed alert is still in the action centre.
- **The alert window is OfficeKit's, never yours.** Title, body and button labels are shown as **plain text**: `<b>` and `<script>` appear as those characters, and there are no links. Titles are cut to 200 characters, bodies to 1,000 and labels to 24; control and right-to-left override characters are dropped. Your button ids can't be `snooze` or `dismiss`.
- **Repeating jobs** move to their next time when the alert is answered (a button or Dismiss; a snooze keeps the repeat). If you move a repeating job on yourself, pass `anchor` (the original time) so month ends and daylight-saving changes stay right.
- **Missed jobs** (the PC was asleep or OfficeKit wasn't running for more than a minute after the due time) are shown once, on the next start, as **one** alert, “You missed 3 reminders”, with the list. A repeating job doesn't fire once for every missed occurrence: it just moves to its next time.
- A job of a module that is switched off, or whose permissions aren't approved, doesn't fire. It is kept and carries on when the module is turned back on.

### Shared data between modules

Contacts and Templates are separate, isolated modules, but Templates can suggest the names from Contacts. One module **offers**, another **uses**, and the person approves it:

```json
// Contacts' module.json
"contributes": { "shares": [{ "id": "people", "title": "names, companies and emails", "fields": ["name", "company", "email"] }] }

// Templates' module.json
"uses": ["contacts/people"]
```

```js
await ok.share.publish("people", rows);            // Contacts, after every change: [{name, company, email}, …]
const people = await ok.share.get("contacts/people");   // Templates: [] when Contacts isn't installed or switched on
ok.on("share.changed", async () => { /* read again */ });
```

- The prompt shows the `uses` in plain words: “Read names, companies and emails from Contacts”. Templates must work when Contacts isn't there, because `get` just returns `[]`.
- **Enforced in Rust:** the consumer must list the exact `module/share` **and** have it approved; the provider can only publish a share it declares; every row is cut down to the declared fields (as text, up to 300 characters each) and a share holds at most 20,000 rows. The rows are kept in the provider's `.core` folder, so they're there without opening the provider.

### Quick Search items that open a pop-up

`ok.search.publish([{ id, title, subtitle?, keywords?, popup? }])`: with `popup: "quick"` (one of your pop-up ids), choosing the item opens that pop-up and sends it `command {itemId}`, instead of opening your main page. Templates uses this to open its fill form.

## Make it look native: `/_sdk/ok.css`

Add one line and a module looks like the rest of OfficeKit, in light and dark, with no CSS of your own:

```html
<link rel="stylesheet" href="/_sdk/ok.css" />
<script src="/_sdk/ok.js"></script>
```

The SDK sets `data-theme` (`system`, `light` or `dark`) on `<html>` from the very first paint and keeps it in step with Settings → General (it also fires `theme.changed`). Plain elements are styled directly; the classes below add structure.

| You write | You get |
| --- | --- |
| `<button>`, `<button class="primary">`, `<button class="danger">`, `class="ghost"`, `class="icon"`, `class="chip on"` | Secondary, primary and danger buttons; a borderless one; a square icon button; a toggle chip |
| `<input>`, `<input type="search">`, `<textarea>`, `<select>`, `<label class="check"><input type="checkbox"> …` | Text inputs, a search box with a magnifier, text areas (`class="fill"` for a borderless editor that fills its space), drop-downs, check boxes |
| `<div class="toolbar">…</div>` | A bar for a title and buttons |
| `<ul class="list"><li aria-selected="true">…</li></ul>` | A list with hover and a selected row (use `aria-selected="true"` or `class="selected"`) |
| `<div class="empty"><strong>Nothing here</strong>Say what to do next</div>` | A centred empty state |
| `<div class="split"><aside class="side">…</aside><section class="detail">…</section></div>` | A list on the left and an editor on the right |
| `<span class="badge">3</span>` (`primary`, `success`, `warn`, `danger`) | A small badge |
| `.page`, `.row`, `.col`, `.grow`, `.right`, `.scroll`, `.card`, `.muted`, `.small`, `.ellipsis`, `.prose`, `<kbd>`, `<mark>`, `<code>` | Layout and text helpers (`.prose` styles rendered Markdown) |

The colours, spacing and shapes are CSS variables you can use too: `--ok-bg`, `--ok-panel`, `--ok-panel-2`, `--ok-text`, `--ok-dim`, `--ok-line`, `--ok-primary`, `--ok-danger`, `--ok-success`, `--ok-warn`, `--ok-radius`, `--ok-radius-lg`, `--ok-s1` … `--ok-s5`, `--ok-font`, `--ok-mono`. The file is `core/src-tauri/sdk/ok.css` in the source.

## Build a module with Svelte

You don't need a build step to make a module (the plain-JS `templates/module-basic` is the smallest one). If you like Svelte 5 and TypeScript, use the starter:

1. Copy `OfficeKit2/templates/module-svelte/` to `OfficeKit2/modules-src/<your-id>/`.
2. In `public/module.json` set the `id` (and name, description…). In `package.json` set `"name"` to the id and set `"okpack": { "out": "../../modules/<your-id>" }` so the build lands in the folder OfficeKit reads.
3. `npm install`, then `npm run build`. The result is a normal module folder: `module.json`, the `.html` pages, separate `.js` and `.css` files, the icon. **Commit the built folder** (`OfficeKit2/modules/<id>/`) next to the source, so OfficeKit always runs without a build step.
4. In OfficeKit: Settings → Modules → Reload modules → Turn on.

The starter gives you Vite + Svelte 5 + TypeScript, `src/ok.d.ts` (types for the SDK, generated from `core/sdk/ok.ts` by `npm run build:types` in `OfficeKit2/core`), the OfficeKit look through `ok.css`, and `okpack` wired into `npm run build`, `npm run check` and `npm run pack`.

Things the build already takes care of: scripts are separate files (no inline `<script>`), styles are one file, assets are copied. Things to keep in mind: no `localStorage` (use `ok.storage`), no network, and a hidden or idle module is closed, so save what matters.

`OfficeKit2/modules-src/notes/` is a full example (a Svelte main page, a pop-up, a hidden typed-command page, tests with Vitest).

## `okpack`: check, build and pack

`OfficeKit2/tools/okpack/` is a small Node tool. From a module project (the starter already has it in `package.json`) run it as `npx okpack <command>` or through the npm scripts.

| Command | What it does |
| --- | --- |
| `okpack check <folder>` | Validates a module folder with **the same Rust validator OfficeKit uses** (it runs `officekit2-core.exe --check-module <folder>`), so the rules can never drift apart. It also flags inline `<script>` blocks, inline `onclick=`-style handlers, `javascript:` addresses and anything that loads from the internet (scripts, images, style sheets, `@import`). Plain-English problems are listed with `problem:`; things worth a look with `warning:`. Exit code 0 means fine, 1 means problems. |
| `okpack build [dir]` | Runs the project's Vite build, then `check` on the result. |
| `okpack pack [dir]` | Runs `check`, then writes `<id>-<version>.okmod`: a zip of the built folder (the same bytes every time for the same folder). Installing `.okmod` files and signing come in a later version; for now `pack` only produces the file. |

A project's `package.json` says where the build goes: `"okpack": { "out": "dist" }`.

`okpack` finds OfficeKit's program in `OfficeKit2/core/src-tauri/target/release` (or `fast`, `debug`; the newest wins). Use `--exe <path>` or the `OKPACK_EXE` environment variable to point somewhere else. You can also run the checker yourself:

```
officekit2-core.exe --check-module C:\path\to\my-tool
```

## Development builds reload for you

In a **development build** of OfficeKit (never in a release build) the core watches the modules folders. When a file of a module changes, that module's open pages reload; when its `module.json` changes (or a module folder appears or disappears) OfficeKit rescans, so a new hotkey, page or permission shows up at once. Pair it with `npm run watch` in your project (`vite build --watch`) and you see each save in OfficeKit about a second later. Release builds don't watch anything.

## Good to know

- **Idle unload.** A module's window is closed after it has been out of sight for the idle time (default 10 minutes; Settings → General). It comes back fresh when opened. Keep anything important in `ok.storage`.
- **Pop-ups.** A pop-up page is a separate window from the main page. They don't share variables; share through storage, files and `ok.broadcast`.
- **Updating a module.** Replace the files and bump `version`. If the new version asks for more permissions, the user is asked again.
- **Examples.** `OfficeKit2/modules/sample` uses everything above. `OfficeKit2/modules/nosy` tries to break the rules and must always say PASS. `OfficeKit2/templates/module-basic` is the smallest working module, `OfficeKit2/templates/module-svelte` is the Svelte starter, `OfficeKit2/modules-src/notes` is a real tool, and `modules-src/images` and `modules-src/pdf` show batch work (workers, WebAssembly, saving into a chosen folder). Every change to this API is written down with its reason in `OfficeKit2/docs/api-changes.md`.
