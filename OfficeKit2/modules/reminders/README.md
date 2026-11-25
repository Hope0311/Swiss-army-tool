# Reminders & Timers

Reminders and countdown timers that go off **on time even when OfficeKit is in the background** (closed to the tray, or this tool not open). OfficeKit itself keeps the clock; this module only decides what to remind you about.

## What you can do
- **Say it in plain English:** `in 20m check booking`, `3pm call Ahmad`, `tomorrow 9am send report`, `fri 10am team lunch`, `25/11 2pm invoice` (dates are day/month). A live preview shows what was understood, for example “Friday 28 Nov, 10:00 AM”.
- **Repeat** daily, on weekdays, weekly, monthly or yearly.
- **Alerts** have **Done**, **Snooze 10 min** and **Snooze 1 hour** buttons. If the PC was off or asleep, you get one alert, “You missed 3 reminders”, with the list.
- **Lists:** Upcoming, Repeating and Done (with “Clear done”).
- **Timers and stopwatches:** presets, a custom time, pause and resume, +1 and +5 minutes, reset. Timers keep running when the window is hidden; the alert says “Timer done: <label>”.

## Shortcuts
| Where | What |
| --- | --- |
| `Ctrl+Alt+R` (anywhere) | Quick reminder pop-up. `Enter` saves, `Esc` closes. Change it in Settings → Hotkeys. |
| Quick Search | `r 3pm call Ahmad` saves a reminder; `t 10` or `t 10 tea` starts a 10-minute timer. Your upcoming reminders also show up in Quick Search. |

## Your data
`reminders.json` in this module's folder (`data\reminders\files\`): plain text you can read and back up. The schedule itself is kept by OfficeKit in `data\reminders\.core\`.

## Permissions
- **Show reminders and alerts at times it sets** (`schedule`): needed to go off in the background.
- **Add its own items to Quick Search** (`search`).
