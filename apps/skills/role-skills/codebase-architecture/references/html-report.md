# HTML Report Format

The architectural review is one self-contained HTML file in the OS temp directory. Everything is inline CSS and inline SVG. Do not load Tailwind, Mermaid or fonts from a CDN and do not draw with scripts: previews in messengers and apps open the file with scripts off, and those spots come up blank.

## Scaffold

```html
<!doctype html>
<html lang="ko">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Architecture review for {{repo name}}</title>
    <style>
      :root { color-scheme: light dark; --bg:#fafaf9; --card:#fff; --ink:#0f172a; --mute:#64748b; --line:#cbd5e1;
              --deep:#1e293b; --deep-ink:#f8fafc; --leak:#dc2626; --good:#047857; --warn:#b45309; }
      @media (prefers-color-scheme: dark) {
        :root { --bg:#0c0a09; --card:#1c1917; --ink:#e7e5e4; --mute:#a8a29e; --line:#57534e;
                --deep:#e2e8f0; --deep-ink:#0f172a; --leak:#f87171; --good:#34d399; --warn:#fbbf24; }
      }
      body { margin:0; background:var(--bg); color:var(--ink); font:16px/1.6 system-ui, sans-serif; }
      main { max-width:64rem; margin:0 auto; padding:3rem 1.25rem; display:grid; gap:2.5rem; }
      article { background:var(--card); border:1px solid var(--line); border-radius:.75rem; padding:1.5rem; min-width:0; }
      .badge { border:1px solid currentColor; border-radius:99px; padding:.1rem .6rem; font-size:.8rem; }
      .strong { color:var(--good); } .explore { color:var(--warn); } .speculative { color:var(--mute); }
      .files { font:.85rem/1.6 ui-monospace, monospace; overflow-wrap:anywhere; }
      .pair { display:grid; grid-template-columns:repeat(auto-fit, minmax(min(100%, 18rem), 1fr)); gap:1rem; }
      figure { margin:0; } figcaption { color:var(--mute); font-size:.85rem; } svg { width:100%; height:auto; }
      svg text { fill:var(--ink); font:13px system-ui, sans-serif; }
      .module { fill:none; stroke:var(--ink); } .edge { stroke:var(--mute); fill:none; }
      .seam { stroke:var(--mute); stroke-dasharray:4 4; fill:none; } .leak { stroke:var(--leak); fill:none; }
      .deep { fill:var(--deep); } svg text.on-deep { fill:var(--deep-ink); }
    </style>
  </head>
  <body>
    <main>
      <header>...</header>
      <section id="candidates">...</section>
      <section id="top-recommendation">...</section>
    </main>
  </body>
</html>
```

## Header

Repo name, date, and a compact legend: solid box = module, dashed line = seam, red arrow = leakage, thick dark box = deep module. No introduction paragraph. Straight into the candidates.

## Candidate card

The diagrams carry the weight. Prose is sparse, plain, and uses the glossary terms (from [vocabulary.md](vocabulary.md)) without ceremony.

Each candidate is one `<article>`:

- **Title**: short, names the deepening (e.g. "Collapse the Order intake pipeline").
- **Badge row**: recommendation strength (`Strong` = `.strong`, `Worth exploring` = `.explore`, `Speculative` = `.speculative`), plus a tag for the dependency category (`in-process`, `local-substitutable`, `ports & adapters`, `mock`).
- **Files**: monospaced list, `.files`.
- **Before / After diagram**: the centrepiece. Two columns, side by side (`.pair`), stacked on a phone. See patterns below.
- **Problem**: one sentence. What hurts.
- **Solution**: one sentence. What changes.
- **Wins**: bullets, ≤6 words each. e.g. "Tests hit one interface", "Pricing logic stops leaking", "Delete 4 shallow wrappers".
- **ADR callout** (if applicable): one line in `.explore` colour.

No paragraphs of explanation. If the diagram needs a paragraph to be understood, redraw the diagram.

## Diagram patterns

Pick the pattern that fits the candidate. Mix them. Don't make every diagram look the same. Variety is part of the point.

### Boxes and arrows (the workhorse for dependencies / call flow)

Modules as `<rect>` and `<text>`, calls as `<path>` with an arrow `<marker>`, leakage in `.leak`. In the "after" diagram draw one `.deep` box with its former modules faint inside it. Place every box by coordinates and check that no label is cut or covered.

```html
<figure>
  <svg viewBox="0 0 320 120" role="img" aria-label="Before: OrderHandler calls OrderRepo, which leaks into PricingClient">
    <defs>
      <marker id="tip" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" orient="auto">
        <path d="M0 0 8 4 0 8z" fill="context-stroke" />
      </marker>
    </defs>
    <rect class="module" x="4" y="20" width="110" height="34" rx="6" /><text x="59" y="42" text-anchor="middle">OrderHandler</text>
    <rect class="module" x="206" y="20" width="110" height="34" rx="6" /><text x="261" y="42" text-anchor="middle">OrderRepo</text>
    <rect class="module" x="206" y="80" width="110" height="34" rx="6" /><text x="261" y="102" text-anchor="middle">PricingClient</text>
    <path class="edge" d="M114 37H204" marker-end="url(#tip)" />
    <path class="leak" d="M261 54V78" marker-end="url(#tip)" />
  </svg>
  <figcaption>Before: pricing leaks out of the repo</figcaption>
</figure>
```

### Cross-section (good for layered shallowness)

Stack horizontal bands to show layers a call passes through. Before: 6 thin layers each doing nothing. After: 1 thick band labelled with the consolidated responsibility.

### Mass diagram (good for "interface as wide as implementation")

Two rectangles per module: one for interface surface area, one for implementation. Before: interface rectangle is nearly as tall as the implementation rectangle (shallow). After: interface rectangle is short, implementation rectangle is tall (deep).

### Call-graph collapse

Before: a tree of function calls rendered as nested boxes. After: the same tree collapsed into one box, with the now-internal calls shown faded inside it.

## Style guidance

- Lean editorial, not corporate-dashboard. Generous whitespace. Serif optional for headings.
- Colour sparingly: one accent plus red for leakage and amber for warnings, through the variables above so that dark mode follows.
- Keep diagrams ~320px tall so before/after sits comfortably side by side without scrolling.
- Module labels inside diagrams are small, so they read as schematic, not as UI.
- No scripts. Capture the page once with scripts off, in light, dark and phone width (390px), and look at it before handing it over.

## Top recommendation section

One larger card. Candidate name, one sentence on why, anchor link to its card. That's it.

## Tone

Plain English, concise, but the architectural nouns and verbs come straight from [vocabulary.md](vocabulary.md). Concision is not an excuse to drift.

**Use exactly:** module, interface, implementation, depth, deep, shallow, seam, adapter, leverage, locality.

**Never substitute:** component, service, unit (for module) · API, signature (for interface) · boundary (for seam) · layer, wrapper (for module, when you mean module).

**Phrasings that fit the style:**

- "Order intake module is shallow: interface nearly matches the implementation."
- "Pricing leaks across the seam."
- "Deepen: one interface, one place to test."
- "Two adapters justify the seam: HTTP in prod, in-memory in tests."

**Wins bullets** name the gain in glossary terms: *"locality: bugs concentrate in one module"*, *"leverage: one interface, N call sites"*, *"interface shrinks; implementation absorbs the wrappers"*. Don't write *"easier to maintain"* or *"cleaner code"*, because those terms aren't in the glossary and don't earn their place.

No hedging, no throat-clearing, no "it's worth noting that…". If a sentence could be a bullet, make it a bullet. If a bullet could be cut, cut it. If a term isn't in that glossary, reach for one that is before inventing a new one.
