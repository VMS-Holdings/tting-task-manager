# Ready-made parts

For when the user wants something to take and use instead of having it drawn: moving figures, a component library, page templates, real screens to look at.

A project that already has a design system or UI library keeps it. Look there first, and bring in one of these only for what it lacks or when the user asks. Installing a package, signing in and spending a quota are the user's decision: name the part, what it costs, and what it needs, then go on once they agree.

| Need | Use | Needs |
|---|---|---|
| a line figure that answers the pointer, for a hero, a feature block or an empty state | Hairline | nothing but a DOM; React 18+ only for the React entry |
| components and page templates for a new React app, read through a CLI | Astryx | React 19+, and a StyleX compiler for some page templates |
| real screens, components, logos or icons from other products | 21st | the user's 21st.dev account |

Checked in December 2026 with Hairline 0.5.1, Astryx 0.7.36 and 21st CLI 2.0.9. Where the tool's own help says otherwise, follow the help.

## Hairline

`npm i @lucasmarkes/hairline` (MIT, no dependencies; one figure bundles to about 9 KB gzipped). 33 isometric figures, drawn as SVG.

```ts
import { drawer } from "@lucasmarkes/hairline";
const figure = drawer(element, { label: "빈 서랍 세 칸", play: true });
figure.destroy();
```

In React: `import { Drawer } from "@lucasmarkes/hairline/react"`.

Pick by what the product does, not by looks:

| Subject | Figures |
|---|---|
| nothing here yet, no results | `drawer` `basket` `rail` `sieve` `loupe` `plot` |
| not found, offline | `query` `plug` |
| security, storage | `vault` `padlock` `lockers` `cabinet` |
| network, connections | `router` `dish` `patch` `hub` `relay` |
| developer tools | `terminal` `branches` `rebuild` `stack` `format` `keyboard` |
| devices, layers | `phone` `laptop` `exploded` |
| flow, order, time | `slow` `elevator` `settle` `turntable` `riffle` |
| abstract | `terrain` `phosphor` |

What goes wrong:

- **On a colored background the figure is a white block.** Its faces are filled so that they hide what is behind them. Set `--hairline-plate` to the background color, then set `--hairline-hi`, `-edge`, `-mid` and `-lo` from the darkest line to the faintest in that palette (lightest to faintest on dark).
- **The description read by screen readers is English by default.** Pass `label` in the page's language.
- **It is ES modules only.** An HTML file opened by double-click (`file://`) shows nothing. Bundle it to a classic script and inline it, or serve the page.
- The box is 5:4 and fills its parent's width. Size the parent.
- Touch screens have no hover. Use `play: true` where the movement carries the point; it rests by itself under reduced motion.

No figure for the subject: draw one for this product instead of settling for an unrelated figure.

## Astryx

Meta's design system for React (MIT), made to be read by agents through its CLI. For a new app; in an existing app on another UI stack, keep that stack unless the user asks to move.

shadcn/ui also has a CLI, documentation for agents and ready blocks, so when the user has not named a library, recommend one and give the other as the alternative with the difference that matters to them: shadcn copies component source into the project and styles it with Tailwind; Astryx keeps components in a package, themes them as a set, and comes with about 60 whole-page templates.

1. `npm i @astryxdesign/core @astryxdesign/cli`, then `npx astryx init`. `init` writes a guide into the project's `AGENTS.md`; read the diff if that file already has content.
2. Wire the base once in the app root: import `@astryxdesign/core/reset.css` and `@astryxdesign/core/astryx.css`, `npm i @astryxdesign/theme-neutral`, `npx astryx theme add neutral`, then wrap the app in `<Theme theme={themes[defaultThemeSlug]}>` as the command prints.
3. `npx astryx build "<what the page is for>"` names the closest template and the components to use.
4. `npx astryx template <name> --type page <path>` writes the template. Keep its frame and spacing, replace its content. Install the icon package it names; without it the page does not build.
5. `npx astryx component <Name>` before using a component. Prop names differ from other libraries: text goes in `label`, booleans start with `is` or `has`.

What goes wrong:

- **Search in English.** It matches keywords: "예약 표", "로그인 화면" and "대시보드" match nothing and fall back to an empty shell, while "login page" and "dashboard" find their templates.
- **A template that calls `stylex.create` is a blank page without a StyleX compiler.** `table-filter` calls it, `table` does not; grep the file. In Vite, install `@stylexjs/stylex` and `@stylexjs/unplugin` and put `stylex.vite()` before `react()` in `plugins`. Other bundlers: `npx astryx docs styling-overview stylex-own-code`.
- The templates' text is English sample content. Replace all of it, dates and numbers included. The neutral theme's font, Figtree, has no Hangul, so put the product's Korean font in the theme.

## 21st

A search over real product screens and components. `npx -y @21st-dev/cli@latest setup` signs in and connects the MCP server; `21st find "<query>" --type component|template|site|app|logo|icon` searches and `21st find <id> --out <dir>` copies one result.

- Searching needs the user's sign-in, and copies are limited by their plan (`21st usage`). `setup` changes the settings of the coding agents on the computer, so ask first.
- `@21st-dev/magic` is the old name. It only forwards to the new server, and API keys issued by the old console no longer work.
- `21st check` runs locally without signing in, but it is no substitute for the checks in this skill: on a page full of gradients, emoji and unsupported numbers it reported one font warning.
- A result is someone else's product. Take the structure, not its logo, copy or numbers.
