# Contacts

Your people, with instant search across every field.

## What you can do
- **Keep contacts** with name, company, department, job title, relationship, phone, email and a remark.
- **Search instantly:** type any part of any field. The list also filters by relationship and company.
- **One-click copy** of the email, the phone number, or “name, title, company”, and **start an email** in your email app.
- **CSV:** import from a CSV file (duplicates with the same email, or the same name when there is no email, are skipped, and you are told how many), export to CSV, and save a blank CSV template to fill in with Excel.
- **Quick Search** lists your contacts; choosing one opens it here.
- **Templates:** if the Templates tool is installed and you allowed it, it can suggest your contacts' names and companies when you fill in a reply. It only ever gets name, company and email.

## Shortcuts
| Where | What |
| --- | --- |
| `Ctrl+Alt+C` (anywhere) | Quick find pop-up. Type a name, `↑` `↓` choose, **`Enter`** copies the email, **`Ctrl+P`** copies the phone, **`Ctrl+Enter`** starts an email, `Esc` closes. Change it in Settings → Hotkeys. |
| On the Contacts page | `N` new contact, `Ctrl+S` save. |

## Your data
`contacts.json` in this module's folder (`data\contacts\files\`): plain text you can read and back up. The list offered to Templates is kept by OfficeKit in `data\contacts\.core\`.

## Permissions
- **Read and copy text on your clipboard** (`clipboard`).
- **Add its own items to Quick Search** (`search`).
- **Start an email in your email app** (`email`).
- **Ask you to choose files, then read the ones you choose** (`files:pick`) and **Ask you where to save a file** (`files:save`): for CSV import and export only.
