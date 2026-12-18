# Visual inventory of the boards (14 original boards, plus 10 Session v2 boards added 2026-12-17) (generated 2026-12-14 from source/*.dc.html by a one-off script; the source is the authority)

Each board's source lists every inline SVG, animation, transition, hover rule, gradient and filter. A builder reads this list and then the source lines it points to. No board has a `<canvas>` or an `<img>`: every picture is inline SVG.

- Overview: 18 SVG, 15 keyframes, 33 animation uses -> `inventory/Overview.md`
- Projects: 16 SVG, 15 keyframes, 32 animation uses -> `inventory/Projects.md`
- Sessions: 10 SVG, 15 keyframes, 26 animation uses -> `inventory/Sessions.md`
- Session: 14 SVG, 15 keyframes, 31 animation uses -> `inventory/Session.md`
- Usage: 10 SVG, 15 keyframes, 42 animation uses -> `inventory/Usage.md`
- Loaded: 10 SVG, 15 keyframes, 26 animation uses -> `inventory/Loaded.md`
- Context: 10 SVG, 15 keyframes, 26 animation uses -> `inventory/Context.md`
- Insights: 11 SVG, 15 keyframes, 29 animation uses -> `inventory/Insights.md`
- Live: 15 SVG, 15 keyframes, 26 animation uses -> `inventory/Live.md`
- Settings: 10 SVG, 15 keyframes, 26 animation uses -> `inventory/Settings.md`
- States: 21 SVG, 15 keyframes, 27 animation uses -> `inventory/States.md`
- Palette: 30 SVG, 15 keyframes, 33 animation uses -> `inventory/Palette.md`
- Turnoff: 10 SVG, 15 keyframes, 26 animation uses -> `inventory/Turnoff.md`
- AiRun: 12 SVG, 15 keyframes, 29 animation uses -> `inventory/AiRun.md`

The 15 keyframes are the same in every board (`spec/_shared.md`): nb-flick, nb-flick2, nb-blink, nb-rot, nb-sway, nb-tw, nb-dot, nb-fade, nb-need, nb-gauge, nb-ring, nb-grow, nb-up, nb-ringdraw, nb-pulse. The icons and motion table are in the artifact A5KNeqCxWQHYoXUmNJmM6H (handoff page 881b6dee-3f75-48b3-a4f8-44b1cbaaffb0).

## Session v2 boards (added 2026-12-17, KAK-44)

The 10 Session v2 boards have one file each. Every file lists the inline SVG, the motion rules, the CSS classes used and, for each new element (log row, level mark, kind tag, chips, query box, hover card, scroll thumb, break mark, range band, skeleton, expanded-text box), the reason it exists. The new classes are defined in the extra CSS block of `spec/_shared.md`.

- SessionV2: `inventory/SessionV2.md`
- SessionV2Token: `inventory/SessionV2Token.md`
- Agent: `inventory/Agent.md`
- AgentIdle: `inventory/AgentIdle.md`
- SessionNone: `inventory/SessionNone.md`
- LogFiltered: `inventory/LogFiltered.md`
- LogExpanded: `inventory/LogExpanded.md`
- LogEmpty: `inventory/LogEmpty.md`
- LogDebug: `inventory/LogDebug.md`
- LogLoading: `inventory/LogLoading.md`
