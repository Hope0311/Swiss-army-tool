# Templates

Reply templates with blanks. Pick one, fill in the blanks, and it is copied to the clipboard ready to paste into an email.

## What you can do
- **Write templates** with blanks in curly brackets: `{name}`, `{company}`, `{date}`, `{time}`, `{tomorrow}`, or any field of your own such as `{order no}`. `{date}`, `{time}` and `{tomorrow}` fill themselves in.
- **Pick and copy:** press `Ctrl+Alt+T` anywhere, type to search, press `Enter`, fill in the blanks, press `Enter` again. It is copied **with formatting and as plain text**, so pasting into Outlook keeps line breaks and the font.
- **Names from Contacts:** if the Contacts tool is installed and you allowed it, `{name}` and `{company}` suggest people from it, and choosing a known name fills in the company. Without Contacts everything still works with plain text boxes.
- **Search** by title, category, shortcut keyword or the text itself. Type a template's keyword exactly and it comes first.
- **Quick Search** lists your templates; choosing one opens its fill form in the pop-up.
- **Settings** (Settings → Modules → Templates): the date format (for example `DD/MM/YYYY`) and whether to copy with formatting.

## Shortcuts
| Where | What |
| --- | --- |
| `Ctrl+Alt+T` (anywhere) | Template picker pop-up. `↑` `↓` choose, `Enter` uses it, `Tab` next blank, `Enter` copies, `Esc` goes back or closes. Change it in Settings → Hotkeys. |
| On the Templates page | `N` new template, `Ctrl+S` save. |

## Your data
`templates.json` in this module's folder (`data\templates\files\`): plain text you can read and back up.

## Permissions
- **Read and copy text on your clipboard** (`clipboard`): to copy the filled-in text.
- **Add its own items to Quick Search** (`search`).
- **Read names, companies and emails from Contacts** (`uses: contacts/people`): it is only for the suggestions, and the form works fine without Contacts.
