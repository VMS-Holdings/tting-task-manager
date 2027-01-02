---
title: Task rooms and runs
summary: Plan in the task chat, let Runs do the work, and see what is in progress.
group: runs
order: 1
---

## The task room

![The task room: assignee, due date, project and an approval card](shots/room.en.png)

On the Task screen, click a card and press **Open room** to open its room in Chatting.

- Click the **title** to edit it in place. `Enter` saves and `Esc` puts the old title back.
- Click the **assignee, due date or project** to change it. A task with no assignee is yours.
- Click the **description** to edit it in Markdown. It is saved only when you press **Save** or `⌘Enter`; **Cancel** or `Esc` puts the old text back. If you leave the room without saving, what you wrote stays there while the app is open.
- Combined from, Watch, References, Comments and Activity follow below the description. Only the ones with something in them show. Files attached to the task are under **Attachments**.
- Drag the line between the task and its chat to change the size. Double-click it to fit the text again.
- For a task that came from outside, such as Linear, changes stay in this app. The exception is a task for which a Run made a new Linear issue: press **Done** under “Finish this task?” or finish it in Explorer, and the app comments on that issue and marks it done.

### The task chat

- What you write in the input under the task chat goes to the AI in this room. When you open a Run, it has its own input below it.
- **Hide chat** folds the chat and its input away and gives the room to the description. A reply or an approval that comes meanwhile shows next to **Show chat**.
- Before certain actions, such as sending something out or deleting, the AI asks with an **approval card**. **Show the raw request** opens what the tool received. Add tools that should ask first under **Ask before using** in Settings → Chats & Runs.

### Delete

The trash button in the room head deletes the task with its chat and Runs, and whatever is running stops. The trash button on a Run deletes only that Run. **Undo** in the message that follows brings them back. A chat that started in Free chats is not deleted and stays in that list.

## Runs

- **New run**: pick a role, a model and an effort, write what to do and press **Start run**. You can also ask the AI in the task chat to hand the work over.
- **Goal**: click a Run's goal to edit it. If the Run is working, the AI is told when you save.
- **Results**: check the result and press **Accept** or **Discard**. If something needs fixing, write it in that Run's input.
- **PR**: the card shows whether the PR the Run opened is Draft, Open, Merged or Closed. If no GitHub account on this computer can open a PR in the repository, the Run pushes the branch and you press **Open PR**.
- **Tokens**: the card shows how much of the context is used, and an open Run shows the tokens used so far. Task chats and free chats show this in their head too.
- **Working folder**: when a Run is finished, its folder is removed. A folder with uncommitted changes is kept. The branch always stays.

### Comment on an output

Open **Outputs** and press **Add comment** where something should change. Then press the send button at the bottom, and they go to the Run or chat that made the output.

### Open side by side

- **Split** opens another Run or output to the right or below. You can also drag a Run tab, a Run card or an output card onto the edge of a pane.
- Drag a pane by its title row onto the middle of another pane to swap them. The ⌄ next to a pane's name opens something else in it.
- When only one is open, drag its tab or title row onto an edge. It moves to that side and the Runs list opens in the other half.
- Drag a tab or a card **outside the app window**, or pick **Open in a new window** in the Split menu, to open it in a new window. What you were typing goes with it. **Return to the app window** brings it back. On macOS and Windows you can also drag that window onto the heading of the app window.
- **Show only one** keeps just the pane you picked. Each task remembers its arrangement.

## Work in progress

- **Work** (in the heading) lists up to five things that are running or waiting for you: Runs, chats that are answering, approvals, questions, results to check, mail drafts and messages, collection, scheduled jobs, Marketplace runs, chats that were cut off, tasks asking to be finished, requests and knowledge to check. A row opens its room or screen. **My turn** shows the same count as on Today.
- **See details** opens **Work status**, in this order: my turn, cut off or failed, finished but not seen, working. Pick a row and its chat or Run opens on the right, so you can approve and answer there. Finished work moves to Seen when you open the result or click **Mark as seen**.
- If you quit while a chat is answering or a Run is working, the app asks first. **Keep in tray** closes only the window and the work goes on.
- **AI usage** (the rings in the heading) has one ring per provider. Hover a ring to see each limit, when it resets and what you spent today. A provider with no usage data has no ring.
- **Notifications** (the bell) keeps the notices that appeared briefly on screen. A notice about something you must answer is marked read once you answer it. Choose which kinds notify you in Settings → Notifications. After you sign in to tting, new tting notifications show here too, and the kinds you turn on also go to your tting inbox.
