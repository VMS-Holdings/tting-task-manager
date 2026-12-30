# tting-task-manager

tting-task-manager is a desktop app for **Windows, macOS and Linux** where AI works on your tasks.
Tasks, chats, Runs, knowledge and its graph are kept on your own computer.

- **Tasks from your tools**: Notion, Linear, GitHub, Slack, mail, calendars, KakaoTalk, Teams and more. Work assigned to you comes in as tasks.
- **Chats and Runs**: AI plans in the task's chat and does the work in Runs. It asks before it sends or deletes anything.
- **Mail and calendar**: read, answer and send mail in the app, and see your schedule on Today.
- **Files**: share folders on your computer, edit documents, tables and slides in the app, and let AI read and change text files there.
- **My other computers**: see the tasks on another computer of yours and give it work.
- **Marketplace**: agents, skills and workflows from tting (`api.tting.ai`), run with your tting account.
- **Plugins**: installed from signed GitHub releases of [`VMS-Holdings/tting-task-manager-plugin`](https://github.com/VMS-Holdings/tting-task-manager-plugin). You can also add other GitHub repositories, public or private, or install from a zip or tar.gz file or a folder.
- **Browser sign-in**: Notion, Linear, Atlassian, Trello and GitHub are connected by signing in with your browser. Slack needs a Slack app in your workspace, Figma a personal access token, and most mail services an app password.
- **7 UI languages**: English, 日本語, 简体中文, 한국어, Español, Français, Português (Brasil).

> Status: closed testing. It may not work properly, and builds are not signed or notarized yet.

How to use the app is written in its own Help (`⌘/`). The source of those pages is [`apps/docs`](apps/docs).

## Requirements

tting-task-manager does its work through an AI CLI on your computer. Install at least one and sign in before you start:

- [Claude Code](https://code.claude.com/docs/en/setup)
- [Antigravity CLI](https://antigravity.google/docs/getting-started/?tab=cli)

Without one of them, chats, runs and everything else that uses AI do not work.

## Install

Download the latest build from [task-manager.tting.ai](https://task-manager.tting.ai) or [Releases](https://github.com/VMS-Holdings/tting-task-manager/releases/latest).

| System | File | First launch |
|---|---|---|
| macOS 13 or later, Apple silicon | `tting-task-manager_<version>_aarch64.dmg` | System Settings → Privacy & Security → Open Anyway |
| Windows 10/11, x64 | `tting-task-manager_<version>_x64-setup.exe` | More info → Run anyway |
| Linux, x64 | `.AppImage` · `.deb` · `.rpm` | |

On macOS you can also install from Terminal. macOS does not block an app installed this way:

```bash
curl -fsSL https://task-manager.tting.ai/install.sh | bash
```

After that, the app updates itself.

## Develop

Requirements: Rust (stable), Node.js 22, pnpm 10, and CMake (`brew install cmake` on macOS). CMake builds whisper.cpp,
which voice mode uses to turn speech into text on your computer. On Linux, the Tauri system packages listed in `.github/workflows/ci.yml`.

```bash
cd apps
pnpm install
pnpm desktop            # runs the app (servers are started by the desktop app)
cargo test --workspace  # Rust tests
pnpm i18n:check         # every UI string must exist in all 7 languages
```

Use `TTING_HOME=/some/empty/folder` to run against a throwaway data folder instead of `~/.tting`.

## Releases

`bash apps/scripts/release.sh` on an Apple silicon Mac builds the macOS version and publishes the release (`app-v0.1.<N>`).
It then starts the `app-release` workflow, which builds Windows x64 and Linux x64 from the same tag and adds them to that
release about 15 minutes later. Versions are never bumped by hand.

To install the latest release on a Mac, run `make tting` at the repository root. It downloads the newest release,
checks its SHA-256, installs it as `/Applications/tting-task-manager.app` and clears the quarantine flag.
Your data in `~/.tting` is kept.

## Design

The design documents are maintained in the VMS-Holdings internal workspace and are not published in this repository.

## Secrets policy

No credential of any kind belongs in this repository. Every setting is configured from the in-app **Settings** screen;
secret values are stored only in the secret store (an encrypted file on macOS, Windows Credential Manager, Linux Secret Service).
Every push is scanned with gitleaks (`.github/workflows/secret-scan.yml`). Please enable GitHub secret scanning push protection on forks as well.

If you find a leaked secret, do not open a public issue. Contact the maintainers privately.
