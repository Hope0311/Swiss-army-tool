# To-do

A simple task list that stays out of your way.

## What you can do
- **Add a task in plain English:** `send report fri`, `call Sam tomorrow 3pm`, `pay rent 1/12` (dates are day/month). What was understood is shown before you save. Put a `!` at either end to make it important (★).
- **Views:** **Today** (overdue, due today and starred), **Upcoming** (by date), **All**, and **Done**.
- **Tick it done** (or press `Space`). You can undo straight away. Done tasks can be cleared (also undoable).
- **Reorder** by dragging, or with `Alt`+`↑` / `Alt`+`↓`. `Enter` edits the task, `S` toggles the star, `Delete` asks before deleting and can be undone for 10 seconds.
- **Remind me:** a task with a due **time** can show an alert at that time (with **Done** and **Snooze**), even when OfficeKit is in the background. Pressing **Done** on the alert ticks the task.
- A number next to **To-do** in the sidebar shows how many tasks are due today or overdue.

## Shortcuts
| Where | What |
| --- | --- |
| `Ctrl+Alt+D` (anywhere) | Quick add pop-up. `Enter` adds, `Esc` closes. Change it in Settings → Hotkeys. |
| Quick Search | `td send report fri` adds a task without opening any window. Open tasks also show up in Quick Search. |

## Your data
`todo.json` in this module's folder (`data\todo\files\`): plain text you can read and back up.

## Permissions
- **Show reminders and alerts at times it sets** (`schedule`): only used for tasks where you switch on “Remind me”.
- **Add its own items to Quick Search** (`search`).
