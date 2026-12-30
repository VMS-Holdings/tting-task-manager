---
title: Bring in your tasks
summary: Connect the services you use and get work assigned to you as tasks (Task MCP).
group: start
order: 2
---

Your work in the accounts you connect comes in as tasks. This is called **Task MCP**.

## Connect

![No tasks yet: the services you can connect](shots/services.en.png)

1. Open **Task**. While there are no tasks yet, it lists the services you can connect.
2. Press **Connect** next to a service and follow the steps. For Linear, Notion, Jira and Trello you only sign in with your browser. The others each need something different; see [Connections](../connections/index.md).
3. Come back to the app. Reading starts right away, and work assigned to you appears on the board.

If you already have tasks, add accounts in **Settings → Connections**. While **Show as tasks** is checked in the connect window, work in that account comes in as tasks. To change it later, turn each account on or off under **Task MCP** on the same screen.

## What becomes a task

| Service | A task at once | AI decides |
|---|---|---|
| Linear | Issues assigned to you | Comments that call you |
| Notion | Items assigned to you in the databases you pick | Mentions, assignments, comments on your pages |
| GitHub | Issues and PRs assigned to you | Review requests, posts that call you |
| Jira | Issues assigned to you | |
| Trello | Cards you are a member of | |
| Mail | | Mail from people, Notion notification mail |
| Slack | | Messages that call you |
| Figma | | Comments that mention you, in files linked on Slack, Linear, or mail |
| Microsoft Teams | | One-to-one messages, group and channel messages that mention you |
| KakaoTalk (Mac) | | One-to-one messages, group messages that say your name |

LINE, WhatsApp and Apple Messages do not become tasks. Messages, mentions, review requests and comments older than 14 days are not brought in either.

- When AI finds it unclear, choose **Make it a task** or **Not a task** in **My turn** on Today.
- **Received** shows why AI decided so, and you can change it. AI takes your choice into account next time.
- In **Task MCP settings**, write what counts as a task. With two or more workspaces, also pick the one the tasks go into.
- **Notion** reads your notifications as soon as you turn it on. It looks in pages you created or viewed recently, pages shared with you, your favorites, and their databases. Edits by other people stay in **Received** and do not become tasks. If you add database links, items assigned to you there become tasks at once.
- Access requests, invitations and reminders from Notion come only by mail. Connect the mail account that gets your Notion notifications, and turn on **Always send email notifications** in Notion's notification settings.
- **Figma** finds the files by itself once you turn it on. It looks for Figma links on your connected Slack and Linear and in collected mail, and reads up to 30 of the most recently shared files. For a file that is not linked there, add its link in **Task MCP settings**.
- When the status, title, due date or comments change in the original, the task changes too. Changing the title or status of a task does not change the original. The exception is a Linear issue that a Run made: when you finish the task, the app adds a comment and marks the issue done ([Task room and Runs](../task-room/index.md)).

If you need another service, use **Open a GitHub issue** under **Settings → Connections → Task MCP**. For how to connect each service, see [Connections](../connections/index.md).
