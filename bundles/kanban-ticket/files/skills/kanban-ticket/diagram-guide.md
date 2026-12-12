How to write a draw.io diagram for the board: read before drawing or changing one.
Condensed from the board's own guide (board 5.6.0, MCP server `kanban-mcp` 1.27.0); if `kb doctor` shows another `kanban-mcp` version, `kb call docs_read '{"action":"diagram_guide"}'` is the original.

## When

- Boxes and arrows a team will edit: a Diagram in the page or ticket it explains. A screen's look: a Canvas. A Sketch is a person's: read it (`kb sketch show ID --path DIR`), never draw one.
- Draw only when words are hard to follow (over three parts, branches, an order); beside the words, never instead.
- One question per diagram, about 25 shapes at most, else more pages (one `<diagram>` each) or overview + detail.
- Flowchart: one direction; start/end pills, step boxes, decision diamonds. Sequence: lifelines on top, messages down in time order. States: arrows named by event. Architecture: groups for what is deployed together. Data model: entity shapes with key fields, crow's-foot ends.

## Layout

- `gridSize="10"`; every `x`, `y`, `width`, `height` a multiple of 10.
- Sizes: step 160x60, decision 120x80, start/end 120x40, data store 120x70, note 160x60. A long label widens the box by 40s, never smaller text.
- 40 between shapes in a row, 80 between ranks, 40 padding in a group or lane.
- Main path straight, centres aligned; branches to the side; a loop back goes around the outside. Arrows from the middle of a side, never across a shape; fix crossings by moving shapes, not bends.

## Styles (by role; reuse the project's palette if `kb diagrams` shows one)

- Step: `rounded=1;arcSize=12;whiteSpace=wrap;html=1;fillColor=#FFFFFF;strokeColor=#475569;fontColor=#0F172A;fontSize=13;`
- Decision: `rhombus;` + the step style without `rounded=1;arcSize=12;`
- Start/end: step with `arcSize=50;fillColor=#F1F5F9;`
- Focus (1-2 shapes): step + `fillColor=#DBEAFE;strokeColor=#1D4ED8;fontStyle=1;`. Error path: step + `fillColor=#FEF2F2;strokeColor=#B91C1C;`. Outside our system: step + `dashed=1;`
- Data store: `shape=cylinder3;boundedLbl=1;size=10;whiteSpace=wrap;html=1;fillColor=#FFFFFF;strokeColor=#475569;fontSize=13;`
- Group/lane: `swimlane;startSize=30;html=1;fillColor=#F8FAFC;strokeColor=#CBD5E1;fontStyle=1;fontSize=13;` (+ `horizontal=0;` for a lane on the left)
- Note: `shape=note;size=14;whiteSpace=wrap;html=1;fillColor=#FEF9C3;strokeColor=#CA8A04;fontSize=12;align=left;spacingLeft=8;`
- Arrow: `edgeStyle=orthogonalEdgeStyle;rounded=1;html=1;endArrow=block;endFill=1;strokeColor=#475569;fontSize=12;fontColor=#334155;`
- One meaning per colour, said by the label too. No shadows, gradients, 3D.

## Labels and groups

- Steps: verb phrases, sentence case, under six words. Things: nouns. Decisions: questions, every exit labelled (`Yes`/`No`). Label an arrow only when it carries something (data, event, condition, protocol).
- The product's words: no ticket keys, field names, abbreviations.
- A child has `parent="<group id>"`, `x`/`y` relative to the group. Lanes: one per actor, equal width or height, no gap.

## The file

- Plain XML, never compressed. Ids say what they are.
- Cells `0` and `1` first; shapes `vertex="1" parent="1"`; links `edge="1"` with `source`/`target` ids of shapes on the same page.
- In `value`: line break `&lt;br&gt;`; escape `&`, `<`, `"`.
- Loop-back bends, on the grid, page coordinates: `<mxGeometry relative="1" as="geometry"><Array as="points"><mxPoint x="540" y="180"/></Array></mxGeometry>`.

```xml
<mxfile><diagram name="Login"><mxGraphModel gridSize="10" grid="1"><root>
  <mxCell id="0"/><mxCell id="1" parent="0"/>
  <mxCell id="form" value="Fill in the form" style="rounded=1;arcSize=12;whiteSpace=wrap;html=1;fillColor=#FFFFFF;strokeColor=#475569;fontColor=#0F172A;fontSize=13;" vertex="1" parent="1">
    <mxGeometry x="40" y="40" width="160" height="60" as="geometry"/></mxCell>
  <mxCell id="check" value="Check the password" style="rounded=1;arcSize=12;whiteSpace=wrap;html=1;fillColor=#DBEAFE;strokeColor=#1D4ED8;fontColor=#0F172A;fontSize=13;fontStyle=1;" vertex="1" parent="1">
    <mxGeometry x="40" y="180" width="160" height="60" as="geometry"/></mxCell>
  <mxCell id="home" value="Home" style="rounded=1;arcSize=50;whiteSpace=wrap;html=1;fillColor=#F1F5F9;strokeColor=#475569;fontColor=#0F172A;fontSize=13;" vertex="1" parent="1">
    <mxGeometry x="60" y="320" width="120" height="40" as="geometry"/></mxCell>
  <mxCell id="e-form-check" style="edgeStyle=orthogonalEdgeStyle;rounded=1;html=1;endArrow=block;endFill=1;strokeColor=#475569;fontSize=12;fontColor=#334155;" edge="1" parent="1" source="form" target="check">
    <mxGeometry relative="1" as="geometry"/></mxCell>
  <mxCell id="e-check-home" value="Valid" style="edgeStyle=orthogonalEdgeStyle;rounded=1;html=1;endArrow=block;endFill=1;strokeColor=#475569;fontSize=12;fontColor=#334155;" edge="1" parent="1" source="check" target="home">
    <mxGeometry relative="1" as="geometry"/></mxCell>
</root></mxGraphModel></diagram></mxfile>
```

## Commands

- `kb diagram new PROJECT FILE.drawio --title T [--summary S]`; put the printed `[Name](diagram:dg_…)` on its own line beside its words: `kb doc edit PAGE --section S --mode append --text '[Name](diagram:dg_…)'`.
- Change: `kb diagram show ID --path OUT.drawio [--force]` prints the model and `version`, writes the file. Change only your cells; every other id, position, size, style, label stays; never regenerate the file or rename an id. A new shape takes its neighbours' style and a free grid spot; make room by moving whole ranks or lanes by 80 or 40. `kb diagram save ID OUT.drawio --base N`; stale is refused: show, redo, save.
- Look: `kb call docs_read '{"action":"picture","path":"/abs/FILE.drawio"}'` (or `"diagram_id"`) writes a PNG: check main path, overlaps, labels fit, exits labelled. The save answer lists `problems` (links to nothing, stacked shapes): fix, look again.
- The line shows the latest version: never post the PNG beside it.
- `kb diagrams [PROJECT]`, `kb diagram rm ID --yes`, `kb diagram restore ID`.
