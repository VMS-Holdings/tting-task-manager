---
title: Automations
summary: Get told when a source changes, and hand work to AI on a schedule.
group: auto
order: 1
---

The **Automations** screen in the side navigation has the tabs Watch, Scheduler and System loops. They run while the app is open. Closing the window to the tray is fine. Anything due while the app was closed is skipped, except the jobs you turn on in [Assistant setup](../assistant-setup/index.md), which still run if you open the app a little late.

## Watch

Checks whether the source behind a link in a task has changed. When AI sees an important change, a comment on the task says what is different, and you get a notification.

- A task with a link in its text is watched by itself. To add one yourself, press **Add watch** and pick a task. If the task has a link to its source, it is filled in; if not, enter one yourself.
- **Check now** checks right away. Pause or remove a watch from the menu on its row. When the task is done, the watch ends too. If a check fails five times in a row, that link is turned off and you are told.
- A watch never changes the task's status and never starts a run.

## Scheduler

![Scheduler in Automations: New schedule](shots/schedules.en.png)

Starts a run at the times you set. The task is made only the first time; after that a new run starts on the same task. If the last run is still working, that round is skipped.

- In **New schedule**, write a title and what to do, then set how it repeats: days and time, every so many minutes, or cron. You can also pick a model and a role.
- **Scheduled prompts** do not create tasks. They run the instruction you wrote on a model and keep the result in **History**. With tools set to **May read my tasks, chats and memory**, the job only reads and does not change or send anything. **Run now** tries it right away. With **Notify when done** and **Only when there is something to tell** both on, a run where the AI answers that there is nothing to tell sends no notification.
- Ready-made jobs such as the morning briefing are in [Assistant setup](../assistant-setup/index.md).
- **Start runs on many tasks** starts a run with the same instruction on every task you filter by status, topic or search, up to 20 at a time.

## System loops

These jobs collect items from the services you connected and sort them. Turn each one on or off and change how often it runs. For the jobs that use AI, a longer interval uses less of your limit. **Enrich** can be set to run only on weekdays.
