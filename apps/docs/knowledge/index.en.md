---
title: Knowledge, the graph and people
summary: Look up and check the knowledge that builds up as you work.
group: knowledge
order: 0
---

AI picks out what is worth reusing from task chats, Runs and the work news that comes in from your connected services, and saves it as knowledge. It looks this up the next time it works. News unrelated to work and company-life rules are not saved.

## Check it

Work news is saved without asking. If it says something saved has changed, the knowledge is updated and the old version stays under **Changes**.

If AI cannot tell which is right, or it differs from knowledge you confirmed, **Knowledge to check** appears in **My turn** on Today. Pick the right one of the new information and the saved knowledge, or press **Keep both**.

When a Run finishes, the knowledge from it is listed under the result. It is saved when you accept the result, and not saved if you discard it.

## Graph

Open **Graph** in the side navigation to see how pieces of knowledge connect.

![Graph: filters, canvas and the selected knowledge](shots/graph.en.png)

- Search, or filter by type (decision, fact, rule, promise, preference and more) and by entity (system, project, person and more).
- Press a piece of knowledge to see what holds **Now**, its **Changes**, the **Work behind it**, the **Evidence** and the **People** involved.
- **Refresh relations** looks for the links between pieces of knowledge again.

Search also finds knowledge and tasks that mean the same thing in different words. It downloads a model (214 MB) once and runs only on this computer. To turn it off, use **Search by meaning** in **Settings → General**.

## People

**People** in the side navigation shows tasks and events for you and each person you work with. Add the people you work with under `people` in the **Settings file** in **Settings → Advanced**.

```yaml
people:
  - handle: me
    name: Me
    me: true
  - handle: mina
    name: Mina Park
    email: mina@example.com
```

Once you connect services such as Slack, GitHub or Linear, your events and contacts with them show on the timeline.

- The **Timeline** shows events, due dates, contacts and finished tasks from the last 2 weeks and the next 2 weeks.
- Press a person to see their open tasks, scrum and this week's records.
- You can sort people into a **Group**.
- If items are not linked to the right person, enter that person's email or service IDs under **Accounts**.
