# Notes

Quick notes as plain Markdown files, for OfficeKit 2.0.

- **Notes page** (sidebar): a list (pinned first, then newest first), search over the text, Markdown preview, pin, and a Trash you can restore from. Notes are never deleted for good.
- **Quick note** (`Ctrl+Alt+N`, from anywhere): a box with the cursor ready. `Tab` switches between "new note" and "add to today's daily log". `Ctrl+Enter` or `Esc` saves and closes; clicking away saves too. Nothing typed means nothing saved.
- **Quick Search** (`Ctrl+Alt+Space`): finds your notes. Type `n buy toner` and press Enter to save "buy toner" as a new note without opening anything.
- **Keys on the Notes page:** `N` new note, `Ctrl+F` search, `Esc` leaves the preview.

## Where the notes are

Plain `.md` files in `Documents\OfficeKit2\data\notes\files\` (deleted ones in its `.trash` folder). Pinned notes are remembered in `Documents\OfficeKit2\data\notes\store.json`.

## Bring your OfficeKit 1.0 notes across

To bring your 1.0 notes across, copy the contents of `Documents\OfficeKit\Notes\` (including `.trash`) into `Documents\OfficeKit2\data\notes\files\`.

Open Notes and they are all there. (1.0 remembered pinned notes in `notes-meta.json`; pin them again here.)

If you moved the data folder in Settings, use that folder instead of `Documents\OfficeKit2`.
