---
title: Moving your data
summary: Export, import, and bring in data from other tools.
group: settings
order: 5
---

Move tasks, chats, Runs, attachments, memory, knowledge, the graph, vaults and notes in **Settings → Import & export**. Passwords, sign-ins, settings, plugins, automations and notifications are not included. On a new computer, connect your services and turn on your automations again.

## Export

Pick the kinds under **What to export** and export them. This makes a new folder `tting-task-manager-<date>-<time>`. Records are split into folders by the day they were made (`records/2026-12-18/task.jsonl`), next to the guide `README.md`, `schema.json` and a `manifest.json` with the time of the export. If you pick days, only what was made then is exported, and records without a date are left out.

## Import

Pick a folder that tting-task-manager exported or that follows the same rules. For a `.tar.gz` or `.jsonl` file, type its path and press **Check**. It first shows how many records per kind would be new, changed, unchanged, different or failed, and nothing changes until you press Import. Importing the same folder twice makes no copies, and nothing is deleted.

When a record is already here, the newer one is kept. A vault document that differs is left as it is and listed. Under **When a record is already here** you can instead only add what is missing, or replace it with the imported one. A backup is made before replacing.

## Data from another tool

1. Press **Install in AI apps**, and on the screen that opens add the tting-task-manager skill and MCP to the CLI you use.
2. Pick where to put the folder and press **Make folder**.
3. Paste the text shown there into an agent such as Claude Code. The agent reads the guide in the skill, writes a script that converts your data, and fills the folder.
4. Import that folder.

## Ask for it

You can also ask in a chat (“export all my data”), or ask another agent that you connected in **Settings → Command line**.
