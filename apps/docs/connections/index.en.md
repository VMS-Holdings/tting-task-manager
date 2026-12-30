---
title: Connections
summary: How to connect an account for each service.
group: settings
order: 0
---

In **Settings → Connections**, press **Add account** next to a service. You can connect several accounts for each service.

When you connect, you choose what the account is used for. Everything is checked at first, so clear what you do not want before you connect.

- **Show as tasks**: work in that account comes in as tasks. For the rules, see [Bring in your tasks](../get-tasks/index.md).
- **Allow writing**: AI can write to that service. It is called **Send mail** for email, **Edit calendar** for calendars, **Send messages** for Slack, KakaoTalk and Teams, and **Post comments** for Figma.

## Services

- **Notion, Linear, Atlassian, Trello**: sign in with your browser, and you are done.
- **GitHub**: enter the code the app shows on the GitHub page in your browser. This uses GitHub's own tool `gh`; if it is not installed, the window shows where to get it.
- **Email**: each service has its own row, such as Google Gmail, Naver Email and iCloud Mail. If yours is not listed, use **Other email** and enter your address. Most services need an app password, and the window opens the page where you make it. Outlook.com and Microsoft 365 mail cannot be connected because they do not accept a password.
- **Calendars**: Google Calendar, Outlook and iCloud connect with the calendar's own address and are read only. With a CalDAV server or Naver Calendar you can also add and change events. Naver Calendar is connected separately from Naver Email.
- **Slack**: connect through a Slack app you make in your own workspace. For the steps, see [Connect Slack](../slack/index.md).
- **Figma**: generate a token in Figma and paste it. For the steps, see [Connect Figma](../figma/index.md).

Mail, messages and Figma comments that AI writes go out only after you check them on Today and press **Send** or **Post**. You can also send mail from **To send** on the Mail screen.

## Messengers on this computer

KakaoTalk, Teams, LINE, WhatsApp and Apple Messages are read from the apps installed on this computer. Press **Connect** under **Messenger** to see which permissions are needed and what to check. Turn on tting-task-manager in System Settings, then press **Connect** once more. Full Disk Access takes effect after you reopen the app. macOS may ask for the permissions again after the app is updated.

| App | Computer | Permission | What it does |
| --- | --- | --- | --- |
| KakaoTalk | Mac | Accessibility. To collect incoming messages, Full Disk Access too | Read and send |
| Microsoft Teams | Mac, Windows | Full Disk Access on a Mac. To send, Accessibility too | Read. Send on a Mac only |
| Apple Messages, WhatsApp | Mac | Full Disk Access | Read |
| LINE | Mac | Full Disk Access | Read notifications that arrive after you connect |

- **KakaoTalk**: with Accessibility alone, only today's last message in each chat is collected. Turn on **Open chats to read them** to let AI open a chat and read more; the other person then sees it as read. It is off at first.
- **Teams**: reads the recent chats that the Teams app keeps, without marking them as read. The Teams window comes to the front for a moment when a message is sent. Messages cannot be sent to a channel.
- **Apple Messages, WhatsApp**: nothing is marked as read. If text messages are missing, turn on Text Message Forwarding in the Messages settings on your iPhone. Codes sent by text message are hidden from AI.
- **LINE**: earlier chats cannot be read because LINE keeps them encrypted. Keep LINE open, with its notifications and message previews on.

## Services connected somewhere else

- **Services connected in Claude Code**: press **Show list** to see the services you already connected in Claude Code. Chats that use a Claude Code model can use them right away. To get tasks from them, or to see them on the Mail screen and in your schedule, connect them here too.
- **Custom MCP servers**: enter a remote MCP address and sign in with your browser. You cannot get tasks from these.
- **Connectors in your tting account**: sign in to tting to see the connectors in your account. You manage them on tting.

## Rename or disconnect

Use the menu on the connection row.

- **Rename…**: set a name and a note. If you have several accounts, AI reads them to pick which one to use.
- **Disconnect**: deletes the sign-in from this computer. Items already collected stay.
- **Reconnect**: press it when you see “Sign in again”. For mail, calendars and Figma, press **Change…** and enter the new password, address or token.
