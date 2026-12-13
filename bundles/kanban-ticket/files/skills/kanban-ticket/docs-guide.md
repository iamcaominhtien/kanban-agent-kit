How to write Docs pages through `kb`: read before writing one.
Condensed from the board's own guide (board 5.6.0, MCP server `kanban-mcp` 1.27.0); if `kb doctor` shows another `kanban-mcp` version, `kb call docs_read '{"action":"docs_guide"}'` is the original.

## Where it goes

- **Page**: what outlives the ticket (spec, decision, how-to), not a repo Markdown file; a ticket's spec: a linked page + a ticket comment with its decision and `[[Page]]`. **Ticket comment**: this work only. **Inline comment**: a question on one sentence. **Branch file**: docs that change with the code.
- Link, never paste between page and comment. From a file: `kb doc import PROJECT PATH`.
- `kb search WORDS --project P` first; update an existing page, no duplicate. Nest it under its parent (`kb docs PROJECT`); no top-level page per ticket.
- The body starts at `##`, never a `#` title. Short, true `--note`s.

## Read, then edit a part

- `kb doc PAGE` prints `Title (vN, status)` and the text without markers, cut at 4000 (`--full`, `--section S`, `--outline`). With markers: `--blocks --full`.
- Settings: `kb call docs_read '{"action":"get","page_id":"ID"}'`. Highlights are hints, not orders.

`kb doc edit PAGE TARGET [--mode M] (--text T | --file F) --base N [--note N] [--draft]` (N: version read).
- `--block b-xxxxxx`, modes `replace` (default; keeps the id, and attributes if the same kind of block), `after`, `delete`, `attrs --attrs '{"align":"center"}'` (marker names, `null` clears).
- `--section "Heading"` (with sub-sections): replaces the body, heading stays (a same-level heading first renames it); `append`, `prepend`, `before`/`after` (e.g. a new `## Section`).
- `--find "exact text"`: must match exactly once, spans and escapes included; widen it if not unique; gone: read again.
- `--mode append` alone: page end.
- A target changed since `--base` is refused (exit 3) with its current text: redo your change on it. Appending twice adds twice.
- Table cells: `kb call docs_write '{"action":"edit","page_id":"ID","block_id":"b-x","mode":"attrs","cells":"A1:D1","attrs":{…}}'` (row 1 first), attrs `background` (highlight colour or `#rrggbb`), `align` (left/center/right), `verticalAlign` (top/middle/bottom), `border` (`"top bottom"`, `"none"`, null all), `borderStyle` (thick/dashed), `borderColor`, `padding` (tight/roomy).
- Several changes, all or nothing: `kb call docs_write '{"action":"edit","page_id":"ID","base_version":N,"items":[{"section":"S","markdown":"…"},{"find":"…","markdown":"…"}]}'`.
- `kb doc update PAGE --base N --file F`: whole page, only for one written from scratch; send it as `--blocks --full` gave it (a kept marker keeps its id; a left-out placeholder stays).
- `--draft` is unpublished; publish it (`update`) before an `edit`.

## Annotated Markdown

A marker line before each block (id + non-default attributes, spaces in double quotes), blank line between blocks: `<!-- #b-77c1aa placement=center caption="A team" -->` then `![alt](/uploads/a.png)`.
**Keep the markers of kept blocks unchanged.** A new block needs none, or one without id: `<!-- align=center -->`.

- paragraph, heading: `align` (left/center/right/justify), `indent` (1, 2…), `line-height`, `before`/`after` (px); paragraph: `variant` (lead/small), `dropcap` (2-5), `dropCapStyle=raised`, `dropCapColor`, `dropCapFont=body`
- picture: `placement` (block/left/center/right/floatLeft/floatRight), `width` (%), `px`, `caption`, `href`, `border` (thin/medium/thick), `borderColor`, `radius`, `shadow=true`/`shadowStyle=soft`, `gap` (px)
- pull quote: `<!-- pullQuote -->` then `> words`; `align`, `source`
- quote: `variant` (plain/serif/card), `source`
- callout: `kind` (info/warning/success/danger/note/custom), `title`, `color`, `icon` (info/warning/check/bulb/flag/heart/book/bell/lock/pin/sparkle/tag), `style` (soft/bar/outline)
- code: `lang`, `file`, `numbers=true`, `lines="2-4"`, `wrap=true`, `theme` (light/dark), `diff=true`
- list: `style` (disc/circle/square/dash; decimal/lower-alpha/upper-alpha/lower-roman/upper-roman/decimal-paren), `start`
- table: `style` (plain/lined/striped/boxed/minimal), `width` (full/fit), `banded=true`, `borders` (rows/outer/none), `spacing` (tight/roomy), `align`, `caption`
- divider: `style` (line/short/dots/stars/fleuron/wave/thick/double)
- columns: `<!-- columns ratio=1:2 -->` (`gap`, `line=true`, `valign=middle`), `<!-- column -->` before each, `<!-- /columns -->`
- video: `caption`, `description`, `poster`, `width`, `loop=true`, `muted=true`, via `--mode attrs`
- Math `$x^2$`, `$$…$$`; name a code block's language.
- Spans: `[w]{color=red}`, `{highlight=pink}`, `{.underline}`, `{.sup}`, `{.sub}`, `{font=lora size=18}`, `{.underline color=teal}`. Yellow: `==w==`, rarely.
- Text colours: ink/slate/green/olive/teal/blue/violet/pink/red/orange/amber/brown. Highlight and shading: yellow/lime/green/teal/blue/violet/pink/red/orange/sand/grey/slate. Keep a person's `#hex`; invent none. Fonts: jakarta/lora/source-serif/merriweather/playfair/inter/jetbrains-mono/caveat.
- Callouts: `> [!INFO]`, `[!WARNING]`, `[!SUCCESS]`, `[!DANGER]`, `[!NOTE]`, then `> text` lines.
- Tables: one line per row, `\|` in cells, equal cells per row.
- Links: `[[Page]]`, `[[Page#Section]]`, `[[Page|text]]`; a ticket is its bare key (`KAK-12`), not in code. Check: `kb call docs_read '{"action":"check_links","refs":["[[P#S]]","KAK-12"]}'`.
- Upload first: `![what it shows](/uploads/…)` (width `![alt|640](…)`), file card `[report.pdf](/uploads/…)` (keep its `fileCard` marker).
- `[Name](diagram:dg_…)`, `![Name](sketch:sk_…)`, `![Name](canvas:cv_…)`: on their own line, as returned.
- Keep escapes as read (`KAK\-12` non-key, `\$`, `\=\=`). `@Name` notifies only in comments. Raw HTML shows as text.

**Placeholders** (video, embeds, merged table): `<!-- #b-91c2de video -->` + `[embed: video · Demo]`; keep both lines; never edit inside one or a diagram/sketch/canvas line. Remove only by `--block ID --mode delete`: **an edit that drops a placeholder is refused.**
- HTML embed: `<!-- htmlEmbed title="Demo" height=480 scripts=true -->` then an `html` code block. With files: `kb upload DIR` (with `index.html`; or .zip/.html, no `--page`), then the returned `<!-- htmlEmbed src="…" -->` line alone. Code block to embed: `--mode attrs --attrs '{"type":"htmlEmbed"}'`.
- New video: `<!-- video caption="…" -->` then `![Demo](/uploads/demo.mp4)`.

- `kb upload FILE [--page PAGE [--section S | --find "sentence" | --block ID]] [--ticket KEY --body T] [--alt T]`: at the page end or after the target; `--ticket` posts a comment; neither: stored, Markdown returned. Ticket only: `kb attach KEY FILE`. No dot folders.

## Settings, templates, export

- `kb call docs_write '{"action":"settings","page_id":"ID","settings":{"width":"wide"}}'` (null resets). Keys: `width` (narrow/normal/wide/full), `margins`/`blockSpacing` (tight/normal/roomy), `view` (continuous/paged), `background` (white/paper/mist/sepia/night), `showOutline`, `outlineDepth` (2/3), `editorOutline`, `bodyFont`/`headingFont`, `textSize` (s/m/l) or `baseSize` (12-22), `lineHeight` (1.4/1.6/1.8/2.0), `paragraphs` (space/indent), `textAlign`, `dropCap`, `cover` (`{"src":"/uploads/a.png"}` or `{"color":"#2e6f40"}`, `height` s/m/l/full, `positionX`/`positionY` 0-100, `fit` fill/fit, `dim` 0-80), `icon` (emoji), `titleStyle` (plain/serif/display/eyebrow) + `eyebrow`, `titleSize` (standard/large/huge), `titleAlign`, `showTitle`/`showByline`/`showReadingTime`/`showEditedBy`, `book` (`{"isBook":true,"numberChapters":true}` on the parent, sub-pages are chapters), `status` (draft/in-review/final/outdated).
- Never send `notForAi`, `aiApply`, `lockedBlocks`, `highlights`, `reviewedAt` (a person's).
- Templates: `kb call docs_read '{"action":"templates","project_id":"ID"}'`, then `kb doc new PROJECT "title" --template TID`.
- Export: `kb call docs_read '{"action":"export","page_id":"ID","path":"/abs/out","format":"pdf"}'` (md/html/docx/pdf; `scope` page/children/book/space); then `kb attach KEY FILE`.

## Comments

- `kb doc comment PAGE --quote "exact words" --text T`: plain text of one paragraph, item or cell as read (no marker, span, escape). One point: the problem and your proposal.
- `kb doc comments PAGE --state open`, read the whole thread, `kb doc reply THREAD --text T` to its last question.
- `kb doc resolve THREAD` only after replying, when the last word asks for nothing (answered, agreed, change done: say section, version). Partial, taste or disagreement: leave open, say what is missing, `@mention` them. Never resolve a thread a person reopened.

## Tickets

- Link once: key on the page, `[[Page]]` in the ticket, or `kb rel KEY doc PAGE`.
- Open tasks to tickets: `kb call docs_write '{"action":"tickets","page_id":"ID"}'` (or `find`, or `items:[{title,text,type,status,assignee}]`): links them, writes each key on its line.

## Hand in

Read it back: headings (`--outline`), `check_links`, equal table cells, alt text. On the ticket: what you wrote, `[[link]]`, what is open.
