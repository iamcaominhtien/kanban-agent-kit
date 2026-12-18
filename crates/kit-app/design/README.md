# Design reference pack: Kanban Kit Monitor (14 boards, plus 10 Session v2 boards, 1440x810)

Date produced: 2026-12-14. Source artifact: slug RMgkHYGyHruaGgUojjNKpg (internal c53eb2a0-b7c6-4190-aeaf-ec7c5bc4097d), version 1797222752-958c. The 10 Session v2 boards were added on 2026-12-17 (KAK-44) from canvas version 1797475293-8fde, owner-approved; the 14 original boards are unchanged.

## Contents

- `boards/NAME.png`: 14 screenshots, 1440x810, animations disabled (end state). Each was opened and checked by eye: all show the real screen.
- `boards/NAME.rects.json`: every visible card, panel, table, pill, button, input, icon and sticker with x, y, w, h in CSS px (from DOM getBoundingClientRect at 1440x810), label, own text, bg, border, shadow, radius, font. Source "DOM getBoundingClientRect".
- `spec/NAME.md`: per-board element tree (hierarchy, boxes, exact texts, colours, borders, shadows, radii, fonts, paddings, layout, links), icons used, link targets, motion. `spec/_shared.md`: the stylesheet shared by all 14 boards, verbatim, plus frame notes.
- `source/`: the 14 original `*.dc.html` board files, `canvas.json`, `index.html`, `ds/tokens.css|json` (older teal tokens, not used by the boards).
- Boards: Overview, Projects, Sessions, Session, Usage, Loaded, Context, Insights, Live, Settings, States, Palette, Turnoff, AiRun. Palette, Turnoff and AiRun are overlay states (command palette; turn-off dialog over Loaded; AI-run dialogs over Insights) with a scrim.

## How it was made (exact commands; reusable)

1. Boards were fetched with the artifact read_file tool (`paths` list saves files to disk) and copied to `source/`.
2. The boards are plain static HTML wrapped in `<x-dc>`/`<helmet>` with `<script src="./support.js">` (the dc-runtime). They contain no templating, so the runtime is not needed. `build_static.py` strips the scripts and the two wrapper tags:
   `python3 build_static.py /tmp/boards`
3. Render (Playwright driving installed Google Chrome; Playwright's own Chromium is not installed; needs network for Google Fonts: Space Grotesk, Be Vietnam Pro, JetBrains Mono, all loaded):
   `python3 -I render.py /tmp/boards`
   (opens each file at viewport 1440x810, waits for fonts, screenshot with animations='disabled', clip 0,0,1440,810, then collects rects). Chrome path used: /Applications/Google Chrome.app/Contents/MacOS/Google Chrome.
4. Specs: `python3 -I gen_spec.py /tmp/boards` (rewrites spec/*.md from the DOM).

## Not produced / caveats

- Nothing missing: 14 PNGs, 14 rects files, 14 specs.
- The runtime (support.js, dc-runtime.js) was not used or fetched; the artifact-type files were not needed. If a board looks different in the real artifact viewer, the viewer's runtime is the only difference source; no such difference was seen in content.
- Animated icons (nb-* classes) are frozen at their end state; hover states are described from CSS, not screenshotted.
- Computed border widths in rects/spec are snapped to whole px (1.5px -> 1px, 2.5px -> 2px); authored values are in spec/_shared.md.
- Specs are generated from the DOM, so they are exact but terse; "where a number comes from" is: all numbers are literal sample text in the board HTML (no formulas); bar/ring sizes are percentages or dasharray values in inline styles of the source file.

## Added in the repository (T02)

- `MANIFEST.sha256`: sha256 of every `boards/*.png` and `boards/*.rects.json`. `tools/design_compare.py` checks it on every run; regenerate it only when a board is really replaced: `python3 -c "import sys; sys.path.insert(0,'tools'); import design_compare as d; d.write_manifest()"`.
- `strings/NAME.json`: every non-empty `text` of `boards/NAME.rects.json`, in order. Generated with:
  `python3 -c "import json,pathlib; [pathlib.Path('crates/kit-app/design/strings',n+'.json').write_text(json.dumps([r['text'] for r in json.load(open(f'crates/kit-app/design/boards/{n}.rects.json'))['rects'] if r.get('text')],ensure_ascii=False,indent=1)+'\n') for n in 'Overview Projects Sessions Session Usage Loaded Context Insights Live Settings States Palette Turnoff AiRun SessionV2 SessionV2Token Agent AgentIdle SessionNone LogFiltered LogExpanded LogEmpty LogDebug LogLoading'.split()]"` (run from the repository root).

## Session v2 boards (added 2026-12-17, KAK-44)

Ten more boards (1440x810) draw the redesigned Session page. The real `Session` board is unchanged (the current app and its tests read it); the new Session page is `SessionV2`.

- SessionV2: agent timeline in subagent focus (idle gaps compressed with a break mark, main as a thin line, Time/Token toggle, range selection, hover card), Tools used card (tools, skills, MCP servers, subagents, hooks), the shared log.
- SessionV2Token: SessionV2 with the toggle on Token (scale over the subagents only, 0 to 28.4M; main as a labelled line outside the scale; minimum bar width 12 px with the true figure printed).
- Agent: a full page per agent (breadcrumb, tokens and cost, tool calls, activity timeline, used skills/MCP/subagents, the log locked to the agent). AgentIdle: an agent still running with zero tool calls.
- SessionNone: a session without subagents.
- Log boards: LogFiltered, LogExpanded (error row with a 5,200-character text that scrolls), LogEmpty (no result), LogDebug (debug records shown), LogLoading.

Same files as for the 14 boards: `boards/NAME.png` and `.rects.json`, `spec/NAME.md`, `strings/NAME.json`, `source/NAME.dc.html`, `inventory/NAME.md`, lines in `MANIFEST.sha256`. `spec/_shared.md` has an extra section with the CSS block these boards add to the shared stylesheet.

`render.py` and `gen_spec.py` take the board names as arguments; without arguments they use the 14 original names:

```
python3 build_static.py /tmp/boards
python3 -I render.py /tmp/boards SessionV2 SessionV2Token Agent AgentIdle SessionNone LogFiltered LogExpanded LogEmpty LogDebug LogLoading
python3 -I gen_spec.py /tmp/boards SessionV2 SessionV2Token Agent AgentIdle SessionNone LogFiltered LogExpanded LogEmpty LogDebug LogLoading
```

`gen_spec.py` rewrites `spec/_shared.md` on every run, including the extra CSS section.
