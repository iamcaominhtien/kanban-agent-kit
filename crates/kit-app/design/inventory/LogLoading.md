# LogLoading: visual inventory

Source: `source/LogLoading.dc.html` (36739 bytes, 205 lines). Picture: `boards/LogLoading.png`. Generated 2026-12-17 for the Session v2 boards of KAK-44; the source is the authority.

## Inline SVG (11)

1. line 193: label=nav-home; viewBox=0 0 48 48; size=24x24
2. line 193: label=nav-folder; viewBox=0 0 48 48; size=24x24
3. line 193: label=agent-test-runner; viewBox=0 0 48 48; size=24x24
4. line 193: label=metric-cost; viewBox=0 0 48 48; size=24x24
5. line 193: label=nav-download; viewBox=0 0 48 48; size=24x24
6. line 193: label=nav-doc; viewBox=0 0 48 48; size=24x24
7. line 193: label=bulb; viewBox=0 0 48 48; size=24x24
8. line 193: label=action-live; viewBox=0 0 48 48; size=24x24
9. line 193: label=nav-settings; viewBox=0 0 48 48; size=24x24
10. line 195: label=action-filter; viewBox=0 0 48 48; size=18x18
11. line 195: label=state-pending; viewBox=0 0 48 48; size=24x24

## Animation, transition, hover, gradient, filter (every occurrence, with its source line)

- line 47: `transition:transform 90ms cubic-bezier(.2,.8,.2,1),box-shadow 90ms cubic-bezier(.2,.8,.2,1)`
- line 48: `.nb:hover`
- line 75: `transition:background 90ms`
- line 76: `transition:transform 90ms cubic-bezier(.2,.8,.2,1)`
- line 82: `.nav:hover`
- line 90: `transition:none`
- line 93: `animation:nb-flick 1.1s ease-in-out infinite`
- line 94: `animation:nb-flick2 .8s ease-in-out infinite`
- line 97: `animation:nb-blink 1.4s steps(2,jump-none) infinite`
- line 99: `animation:nb-rot 12s linear infinite`
- line 100: `animation:nb-rot 1s linear infinite`
- line 102: `animation:nb-sway 3s ease-in-out infinite`
- line 104: `animation:nb-tw 1.6s ease-in-out infinite`
- line 105: `animation:nb-tw 1.6s ease-in-out .8s infinite`
- line 107: `animation:nb-dot 1.2s ease-in-out infinite`
- line 110: `animation:nb-fade 1.6s ease-in-out infinite`
- line 110: `animation:nb-fade 1.6s ease-in-out .5s infinite`
- line 112: `animation:nb-need 3s ease-in-out infinite`
- line 114: `animation:nb-rot 2s linear infinite`
- line 115: `animation:nb-gauge 3s cubic-bezier(.2,.8,.2,1) infinite`
- line 117: `animation:nb-ring 3s ease-in-out infinite`
- line 119: `animation:none!important`
- line 123: `transition:transform 90ms cubic-bezier(.2,.8,.2,1),box-shadow 90ms cubic-bezier(.2,.8,.2,1)`
- line 124: `a.card:hover`
- line 139: `.seg a:hover`
- line 141: `animation:nb-grow .8s cubic-bezier(.2,.8,.2,1) both`
- line 144: `animation:nb-up .7s cubic-bezier(.2,.8,.2,1) both`
- line 145: `animation:nb-ringdraw 1s cubic-bezier(.2,.8,.2,1) 1.1s both`
- line 147: `animation:nb-pulse 1.6s ease-in-out infinite`
- line 153: `animation:none!important`
- line 170: `filter:brightness(.7)`
- line 179: `background:repeating-linear-gradient(135deg,transparent 0 4px,#4A443F55 4px 5px)`

## CSS classes used in this board

Classes of the shared stylesheet (see `spec/_shared.md`): `active`, `card`, `fill`, `input`, `kbd`, `mono`, `nav`, `nb-hand`, `nb-live1`, `nb-live2`, `nb-rays`, `on`, `rail`, `t-body`, `t-body-sm`, `tile`, `toggle`, `track`.

## New elements of the Session v2 boards (with the reason each exists)

- `add`: Variant of a filter chip that adds a filter (menu arrow).
- `brk`: Break mark on the time axis where idle time is compressed (with its real length, for example 45m).
- `fchip`: Filter chip (agent, kind, tool/skill/MCP menus, the selected time range); "add" opens a menu, "lock" is a fixed filter.
- `lhead`: Column header of the log table (time, agent, level, kind, content).
- `lrow`: One log row: time, agent, level, kind, summary (click expands it). Error and warning rows are tinted.
- `lvbtn`: Level count button above the log: shows how many rows of a level (error, warning, info) and toggles it; "off" is a level hidden by default (debug).
- `off`: Level button that is switched off.
- `pill`: Rounded status/count pill from the shared stylesheet (also used for counts in Tools used).
- `qbox`: The log query box: key:value tokens (agent:, level:, tool:); "locked" is the same box on the Agent page where the agent is fixed.
- `qph`: Example text shown in the empty query box (prefixed "ví dụ:" so it does not read as an active filter).
- `seg`: Segmented toggle (Subagent / Cả phiên, Time / Token).
- `skel`: Skeleton row of the loading state of the log.
- `t-h3`: Card title style from the shared stylesheet.
- `warning`: Row or mark state: warning.

## aria-label values (icons and stickers)

- `Mở bảng lệnh`
- `action-filter`
- `action-live`
- `agent-test-runner`
- `bulb`
- `metric-cost`
- `nav-doc`
- `nav-download`
- `nav-folder`
- `nav-home`
- `nav-settings`
- `state-pending`
