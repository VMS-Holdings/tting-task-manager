---
title: Models and skills
summary: Choose models and accounts for your work, and turn skills on and off.
group: settings
order: 3
---

## Models and accounts

In Settings → **Models**, choose a model and effort for chats, runs, task checks and batch jobs, each on its own.

Press **Add account** to sign in to another Claude Code, Antigravity or Codex account with your browser. **Switch** changes the account that tting-task-manager and your terminal use. Antigravity accounts can be added and switched only on a Mac. An account whose sign-in expired shows **Sign in again**.

If the CLI of a chosen model cannot be used, the app works with the other CLI's model. It goes back to your choice once that CLI works again. A chat that has already started keeps its model.

## CLI updates

When a new version of the Claude Code, Antigravity, Codex or Grok CLI is out, you get a notification. Press **Update** under **CLI version** in Settings → **Models**, and the app runs the command that matches how the CLI was installed (official installer, Homebrew, npm and so on). If it needs your administrator password, the button says **Update in terminal**. Chats and runs in progress are not interrupted.

## Skills

Settings → **Skills** has Roles, App instructions, My directories and From your CLIs, in that order.

- **Roles** are what you pick when you delegate a Run: Developer, Designer, Planner, Manager, AI work, Marketing, Video, Sales, HR, Learning, Legal and Personal life. Each role holds skills, and a Run opens only the ones that fit its task, from those you turned on.
- **App instructions** are the instructions tting-task-manager uses in chats, Runs and automations. Unfold a group and click an item to edit it or to go back to the original.
- **My directories** holds your library and the directories you added with **Add directory**. Turn a switch on to add a skill to that CLI and off to take it out. A folder that is taken out is not deleted: it is moved to `~/.tting/skill-library/.removed`.
- **From your CLIs** lists the skills and MCP servers of Claude, Antigravity, Codex, Grok, Gemini CLI and Cursor. It is folded at first; opened, it shows the least used first. Open a skill to see its use by day, its tokens, a quality check and, when you press **Review**, a model's review. **Save to library** keeps it in your library. For an MCP server you can **Sign in** or **Reconnect** here.

### Usage records

The **Usage records** tab gains one line every time a skill or an MCP server is used, in any CLI. There is nothing to turn on, and uses from before you installed the app are filled in where the agent still has them. In the table of days and hours, press a cell to see what was used in that hour, or a date to see the whole day. Only names and times are kept, never the conversation.

### Use it from other AI apps

**Install in AI apps** at the top right turns the tting-task-manager MCP and skill on or off for each AI app. With them on, you can ask that app “which skills did I use yesterday?” or work with your tting-task-manager tasks.

- The Claude desktop app can get the MCP too. After you turn it on, quit Claude completely and open it again.
- In Antigravity and Codex the desktop app and the CLI share the same settings, so you turn it on once.
- For an AI that is not in the list, add the address or the command in this window as an MCP server. Its usage is then recorded too.

### Change roles and skills

1. On the right of a role, choose the model and effort its Runs use, and turn the role on or off. A role that is off is not offered when you delegate a Run.
2. Unfold a role to see its skills. Turn each one on or off, or press **Add skill** to bring one from another role or from your own skills, or to write a new one.
3. Press **Edit** on a skill to edit, add and delete the files in its folder right there. Your edits are kept in `~/.tting/skills/role-skills`, and **Restore** brings back the skill that came with the app.
4. **Edit instructions** changes what the role is told. **Restore** on a role brings back its instructions, model and skill switches. Press **Add role** to make your own.
