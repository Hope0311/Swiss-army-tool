# OfficeKit module API (version 1)

A **module** is a tool that plugs into OfficeKit 2.0. It is a folder of ordinary web files: no program, no installer. OfficeKit reads the folder's `module.json`, adds the tool to the sidebar, Quick Search, hotkeys and Settings, and loads the tool's page only when someone opens it.

Every module runs in its own isolated window: it has **no internet**, can't see other modules or the OfficeKit program, and can only do what its manifest asks for **and** the user approved.

## Try a module in 30 seconds

1. Copy `OfficeKit2/templates/module-basic/` to the modules folder and rename the copy so the **folder name equals the `id`** in `module.json` (for example `my-tool`).
   - The modules folder is `Documents\OfficeKit2\modules\` (or `OfficeKit2-data\modules\` next to the program in portable mode). **Settings → Modules → Open modules folder** opens it.
   - In a development build the repo's `OfficeKit2/modules/` folder is also read.
2. In OfficeKit open **Settings → Modules** and press **Reload modules**. Your module appears in the list. (The list also refreshes whenever Settings opens.)
3. Press **Turn on**. OfficeKit shows what the module asks for; press **Allow**.
4. Click the module in the sidebar. After editing files, close and reopen the tool (or switch it off and on) to load the changes.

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
| `icon` | no | A file inside the folder (for example `icon.svg`). |
| `permissions` | no | A list from the table below. An unknown permission makes the module Broken. |
| `contributes` | no | What the module adds (below). |

### `contributes`

| Key | Fields | What it does |
| --- | --- | --- |
| `pages` | `id`, `title`, `entry` | A page in the sidebar. `entry` is an `.html` file inside the folder. The first page is the module's main page. |
| `commands` | `id`, `title` | A Quick Search command. Running it opens the module and sends it a `command` event: `{commandId}`. |
| `hotkeys` | `id`, `title`, `default`, `popup?` | A global shortcut, like `Ctrl+Alt+S`. With `popup`, it opens that pop-up. Without, it opens the module and sends `{commandId: <hotkey id>, source: "hotkey"}`. Users can rebind it in Settings → Hotkeys. |
| `popups` | `id`, `entry`, `width`, `height` | A small window shown by a hotkey. Width 120 to 2000, height 80 to 2000 (CSS pixels). It closes when it loses focus, on Esc, or when the page calls `ok.ui.close()`. |
| `settings` | `key`, `label`, `type`, `default`, ... | Settings that OfficeKit draws for you on the module's Settings page. See below. |

All ids (pages, commands, hotkeys, popups) use lowercase letters, digits and `-`.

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
| `files:save` | Ask you where to save a file, then save it there | `ok.files.saveAs` |
| `notify` | Show Windows notifications | `ok.notify` |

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
| `ok.files.list(path?)` | none | `[{name, isDir, size}]` |
| `ok.files.delete(path)` | none | Deletes a file or folder. |
| `ok.settings.get(key)` | none | The user's value for one of your settings. |
| `ok.on(name, fn)` / `ok.off(name, fn)` | none | Listen to events (below). `ok.on` returns an "unsubscribe" function. |
| `ok.clipboard.writeText(text)` / `readText()` | `clipboard` | Clipboard text. |
| `ok.search.publish(items)` | `search` | Replaces this module's Quick Search items. Each is `{id, title, subtitle?, keywords?}`; at most 5,000. They are remembered, so Quick Search finds them before the module is opened. |
| `ok.files.pick({multiple?, filters?})` | `files:pick` | Shows the Windows open dialog. Returns `[{handle, name, size}]` (empty if cancelled). `filters` is `[{name, extensions: ["txt"]}]`. |
| `ok.files.readPicked(handle, {as})` | `files:pick` | Reads a file the user picked. The module never learns the real path, and a handle only works for the module that received it. |
| `ok.files.saveAs({defaultName?, filters?}, data)` | `files:save` | Shows the save dialog, then writes `data`. Returns `{saved, name?}`. |
| `ok.notify(title, body?)` | `notify` | A Windows notification. |
| `ok.ui.toast(text)` | none | A short message in OfficeKit's status bar. |
| `ok.ui.close()` | none | Closes the pop-up (when called from a pop-up page). Pop-ups also close on Esc. |
| `ok.ready()` | none | Tell OfficeKit the page has drawn (used for timing and the watchdog). Call it once when your UI is up. |
| `ok.ping()` | none | Round trip to the core. Handy for testing. |

Paths for `ok.files.*` are relative to the module's own folder (`Documents\OfficeKit2\data\<id>\files\`). `..`, backslashes, drive letters (`C:`), absolute paths, Windows device names (`con`, `nul`...) and links that lead outside are all refused.

### Events

OfficeKit sends events only to the module's own windows:

| Event | Payload | When |
| --- | --- | --- |
| `command` | `{commandId}` from a Quick Search command or hotkey, or `{itemId}` for a published item | The user ran something that belongs to this module. If the page is still loading, the event waits and arrives as soon as you call `ok.on("command", ...)`. |
| `settings.changed` | `{key, value}` | The user changed one of the module's settings. |

OfficeKit also pings every open module window every 2 seconds. The SDK answers automatically. If a module stops answering for 5 seconds (for example an endless loop), the user is asked whether to close it or wait. The rest of OfficeKit keeps working either way.

## Good to know

- **Idle unload.** A module's window is closed after it has been out of sight for the idle time (default 10 minutes; Settings → General). It comes back fresh when opened. Keep anything important in `ok.storage`.
- **Pop-ups.** A pop-up page is a separate window from the main page. They don't share variables; share through storage and events.
- **Updating a module.** Replace the files and bump `version`. If the new version asks for more permissions, the user is asked again.
- **Examples.** `OfficeKit2/modules/sample` uses everything above. `OfficeKit2/modules/nosy` tries to break the rules and must always say PASS. `OfficeKit2/templates/module-basic` is the smallest working module.
