# Shared CSS (identical in the 14 original boards; the 10 Session v2 boards add the block under "Extra CSS of the Session v2 boards")

- Every one of the 14 original boards embeds the same stylesheet, copied verbatim below from the `<style>` block of the board file (Overview).
- Fonts loaded by the boards: Google Fonts `Space Grotesk` 500/600/700, `Be Vietnam Pro` 400/500/600/700, `JetBrains Mono` 500.
- Board frame: a 1440x810 box, 2.5px solid #1C1917 border, with a 32px fake title bar (three 12px dots coral/butter/mint with 1.5px ink border, title "Kanban Kit Monitor") then a 232px nav rail and the content column (60px top bar with the search input 420px wide and the pill "Sample data").
- Tokens: see `source/ds/tokens.css` and `tokens.json` for the older teal design-system file shipped in the same artifact; the boards themselves use the `:root` variables below (candy palette), not the teal file.
- Computed border widths in the per-board trees are snapped to whole px by Chrome at 1x (1.5px shows as 1px, 2.5px as 2px); the authored widths are --border-thin 1.5px, --border-base 2px, --border-thick 2.5px (the board frame uses 2.5px).
- Motion rules are the `.nb*` keyframes and `:hover` rules in this CSS (bars grow, flame flickers, hand spins, etc.). The PNGs are taken with animations disabled (end state).

```css

/* Kanban Kit Monitor: Soft Artistic Neo-Brutalism. Tokens first, then recipes. */
:root{
  --bg-canvas:#FFF9F0; --bg-surface:#FFFDF8; --bg-muted:#F3ECE0;
  --ink:#1C1917; --ink-secondary:#4A443F;
  --candy-lavender:#8B72FF; --candy-lavender-soft:#E9E4FF;
  --candy-coral:#FF7A59;    --candy-coral-soft:#FFE4DC;
  --candy-mint:#5CE1B8;     --candy-mint-soft:#DCF9EF;
  --candy-butter:#FFD86B;   --candy-butter-soft:#FFF3CC;
  --candy-blush:#FF9EC2;    --candy-blush-soft:#FFE6F0;
  --info:var(--candy-lavender); --info-soft:var(--candy-lavender-soft);
  --success:var(--candy-mint); --success-soft:var(--candy-mint-soft);
  --warning:var(--candy-butter); --warning-soft:var(--candy-butter-soft);
  --danger:var(--candy-coral); --danger-soft:var(--candy-coral-soft);
  --focus-ring:var(--candy-lavender); --scrim:#1C191780;
  --border-thin:1.5px; --border-base:2px; --border-thick:2.5px;
  --radius-sm:8px; --radius-md:12px; --radius-lg:16px; --radius-pill:9999px;
  --shadow-sm:2px 2px 0 var(--ink); --shadow-md:4px 4px 0 var(--ink); --shadow-lg:6px 6px 0 var(--ink);
  --space-1:4px; --space-2:8px; --space-3:12px; --space-4:16px; --space-5:20px; --space-6:24px; --space-8:32px; --space-10:40px; --space-12:48px;
  --topbar-h:60px; --sidebar-w:232px; --sidebar-w-collapsed:72px; --panel-w:320px; --gap-bento:16px; --titlebar-safe:32px;
  --font-display:"Space Grotesk","Be Vietnam Pro",system-ui,sans-serif;
  --font-sans:"Be Vietnam Pro",Inter,system-ui,sans-serif;
  --font-mono:"JetBrains Mono",ui-monospace,Menlo,monospace;
}
*{box-sizing:border-box}
body{margin:0;background:var(--bg-canvas);color:var(--ink);font:400 15px/24px var(--font-sans)}
.t-display{font:700 44px/48px var(--font-display);letter-spacing:-.02em;text-transform:none}
.t-h1{font:700 32px/38px var(--font-display);letter-spacing:-.01em}
.t-h2{font:700 24px/30px var(--font-display)}
.t-h3{font:600 18px/24px var(--font-display)}
.t-body{font:400 15px/24px var(--font-sans)}
.t-body-sm{font:400 13px/20px var(--font-sans);color:var(--ink-secondary)}
.t-label{font:600 12px/16px var(--font-sans);letter-spacing:.02em}
.t-mono{font:500 13px/20px var(--font-mono)}
/* the tactile press: hard offset shadow, no blur */
.nb{border:var(--border-base) solid var(--ink);border-radius:var(--radius-md);box-shadow:var(--shadow-md);transition:transform 90ms cubic-bezier(.2,.8,.2,1),box-shadow 90ms cubic-bezier(.2,.8,.2,1)}
.nb:hover{transform:translate(-1px,-1px);box-shadow:5px 5px 0 var(--ink)}
.nb:active{transform:translate(4px,4px);box-shadow:0 0 0 var(--ink)}
.nb:focus-visible{outline:3px solid var(--focus-ring);outline-offset:3px}
.nb[disabled],.nb.is-disabled{opacity:1;background:var(--bg-muted);color:var(--ink-secondary);box-shadow:none;border-style:dashed;cursor:not-allowed;transform:none}
.btn{display:inline-flex;align-items:center;gap:var(--space-2);height:40px;padding:0 var(--space-4);font:600 14px/20px var(--font-sans);color:var(--ink);cursor:pointer;background:var(--candy-lavender)}
.btn.secondary{background:var(--bg-surface)}
.btn.tint-mint{background:var(--candy-mint)}.btn.tint-butter{background:var(--candy-butter)}.btn.tint-coral{background:var(--candy-coral)}.btn.tint-blush{background:var(--candy-blush)}
.btn.icon{width:40px;padding:0;justify-content:center;background:var(--bg-surface)}
.card{background:var(--bg-surface);border:var(--border-base) solid var(--ink);border-radius:var(--radius-lg);box-shadow:var(--shadow-md);padding:var(--space-5)}
.card.lavender{background:var(--candy-lavender)}.card.coral{background:var(--candy-coral)}.card.mint{background:var(--candy-mint)}.card.butter{background:var(--candy-butter)}.card.blush{background:var(--candy-blush)}
.card .inner{background:var(--bg-surface);border:var(--border-thin) solid var(--ink);border-radius:var(--radius-md);padding:var(--space-3)}
.input{height:40px;width:100%;padding:0 var(--space-3);background:var(--bg-surface);border:var(--border-base) solid var(--ink);border-radius:var(--radius-sm);font:400 14px/20px var(--font-sans);color:var(--ink)}
.input::placeholder{color:var(--ink-secondary)}
.input:focus-visible{outline:3px solid var(--focus-ring);outline-offset:2px;box-shadow:var(--shadow-sm)}
.kbd{font:500 11px/16px var(--font-mono);padding:0 6px;border:var(--border-thin) solid var(--ink);border-radius:6px;background:var(--bg-muted);color:var(--ink)}
.pill{display:inline-flex;align-items:center;gap:6px;height:24px;padding:0 10px;border:var(--border-thin) solid var(--ink);border-radius:var(--radius-pill);font:600 12px/16px var(--font-sans);background:var(--bg-muted);color:var(--ink)}
.pill.info{background:var(--info-soft)}.pill.success{background:var(--success-soft)}.pill.warning{background:var(--warning-soft)}.pill.danger{background:var(--danger-soft)}
.pill .dot{width:8px;height:8px;border-radius:50%;border:1.5px solid var(--ink);background:var(--ink-secondary)}
.pill.info .dot{background:var(--info)}.pill.success .dot{background:var(--success)}.pill.warning .dot{background:var(--warning)}.pill.danger .dot{background:var(--danger)}
.chip{display:inline-flex;align-items:center;height:28px;padding:0 var(--space-3);border:var(--border-thin) solid var(--ink);border-radius:var(--radius-sm);background:var(--bg-muted);font:500 13px/20px var(--font-sans);color:var(--ink)}
.chip.on{background:var(--candy-butter)}
.ticket{position:relative;background:var(--candy-coral);border:var(--border-base) solid var(--ink);border-radius:var(--radius-md);box-shadow:var(--shadow-md);padding:var(--space-4) var(--space-6)}
.ticket::before,.ticket::after{content:"";position:absolute;top:50%;width:20px;height:20px;margin-top:-10px;border-radius:50%;background:var(--bg-canvas);border:var(--border-base) solid var(--ink)}
.ticket::before{left:-11px;clip-path:inset(0 0 0 50%)}.ticket::after{right:-11px;clip-path:inset(0 50% 0 0)}
.check{appearance:none;width:22px;height:22px;border:var(--border-base) solid var(--ink);border-radius:6px;background:var(--bg-surface);display:inline-grid;place-content:center;cursor:pointer;margin:0}
.check:checked{background:var(--candy-mint);box-shadow:var(--shadow-sm)}.check:checked::after{content:"";width:10px;height:5px;border-left:3px solid var(--ink);border-bottom:3px solid var(--ink);transform:rotate(-45deg) translate(1px,-1px)}
.check:focus-visible{outline:3px solid var(--focus-ring);outline-offset:2px}
.toggle{appearance:none;width:46px;height:26px;border:var(--border-base) solid var(--ink);border-radius:var(--radius-pill);background:var(--bg-muted);position:relative;cursor:pointer;margin:0;transition:background 90ms}
.toggle::after{content:"";position:absolute;top:2px;left:2px;width:18px;height:18px;border:var(--border-thin) solid var(--ink);border-radius:50%;background:var(--bg-surface);transition:transform 90ms cubic-bezier(.2,.8,.2,1)}
.toggle:checked{background:var(--candy-mint)}.toggle:checked::after{transform:translateX(20px)}
.toggle:focus-visible{outline:3px solid var(--focus-ring);outline-offset:2px}
.topbar{height:var(--topbar-h);display:flex;align-items:center;gap:var(--space-4);padding:0 var(--space-5);background:var(--bg-surface);border-bottom:var(--border-base) solid var(--ink)}
.rail{width:var(--sidebar-w);background:var(--bg-surface);border-right:var(--border-base) solid var(--ink);padding:var(--space-4);display:flex;flex-direction:column;gap:var(--space-2)}
.nav{display:flex;align-items:center;gap:var(--space-3);height:44px;padding:0 var(--space-3);border:var(--border-base) solid transparent;border-radius:var(--radius-md);font:600 14px/20px var(--font-sans);color:var(--ink);cursor:pointer}
.nav:hover{background:var(--bg-muted)}
.nav.active{background:var(--candy-butter);border-color:var(--ink);box-shadow:var(--shadow-sm)}
.modal{background:var(--bg-surface);border:var(--border-thick) solid var(--ink);border-radius:var(--radius-lg);box-shadow:var(--shadow-lg);padding:var(--space-6)}
.toast{display:flex;align-items:center;gap:var(--space-3);padding:var(--space-3) var(--space-4);background:var(--candy-mint);border:var(--border-base) solid var(--ink);border-radius:var(--radius-md);box-shadow:var(--shadow-md);font:600 14px/20px var(--font-sans)}
/* static state helpers for previews and docs */
.nb.is-hover{transform:translate(-1px,-1px);box-shadow:5px 5px 0 var(--ink)}
.nb.is-active{transform:translate(4px,4px);box-shadow:0 0 0 var(--ink)}
.nb.is-focus{outline:3px solid var(--focus-ring);outline-offset:3px}
@media (prefers-reduced-motion:reduce){.nb,.toggle,.toggle::after{transition:none}}


.nb-flame{transform-origin:24px 44px;animation:nb-flick 1.1s ease-in-out infinite}
.nb-flame2{transform-origin:24px 41px;animation:nb-flick2 .8s ease-in-out infinite}
@keyframes nb-flick{0%,100%{transform:scaleY(1) rotate(0)}30%{transform:scaleY(1.07) rotate(-2deg)}60%{transform:scaleY(.97) rotate(2deg)}}
@keyframes nb-flick2{0%,100%{transform:scale(1)}50%{transform:scale(1.12,1.18)}}
.nb-rays{animation:nb-blink 1.4s steps(2,jump-none) infinite}
@keyframes nb-blink{0%{opacity:1}50%{opacity:.3}100%{opacity:1}}
.nb-spin-slow{transform-origin:24px 24px;animation:nb-rot 12s linear infinite}
.nb-spin{transform-origin:24px 24px;animation:nb-rot 1s linear infinite}
@keyframes nb-rot{to{transform:rotate(360deg)}}
.nb-sway{transform-origin:24px 43px;animation:nb-sway 3s ease-in-out infinite}
@keyframes nb-sway{0%,100%{transform:rotate(-4deg)}50%{transform:rotate(4deg)}}
.nb-tw{transform-origin:39px 10px;animation:nb-tw 1.6s ease-in-out infinite}
.nb-tw2{transform-origin:8px 38px;animation:nb-tw 1.6s ease-in-out .8s infinite}
@keyframes nb-tw{0%,100%{transform:scale(1)}50%{transform:scale(.2)}}
.nb-dots circle{animation:nb-dot 1.2s ease-in-out infinite}
.nb-dots circle:nth-child(2){animation-delay:.15s}.nb-dots circle:nth-child(3){animation-delay:.3s}
@keyframes nb-dot{0%,100%{transform:translateY(0)}40%{transform:translateY(-3px)}}
.nb-live1{animation:nb-fade 1.6s ease-in-out infinite}.nb-live2{animation:nb-fade 1.6s ease-in-out .5s infinite}
@keyframes nb-fade{0%,100%{opacity:1}50%{opacity:.25}}
.nb-needle{transform-origin:24px 24px;animation:nb-need 3s ease-in-out infinite}
@keyframes nb-need{0%,100%{transform:rotate(-12deg)}50%{transform:rotate(12deg)}}
.nb-hand{transform-origin:24px 27px;animation:nb-rot 2s linear infinite}
.nb-gauge{transform-origin:24px 34px;animation:nb-gauge 3s cubic-bezier(.2,.8,.2,1) infinite}
@keyframes nb-gauge{0%{transform:rotate(-50deg)}20%,100%{transform:rotate(0)}}
.nb-ring{transform-origin:24px 5px;animation:nb-ring 3s ease-in-out infinite}
@keyframes nb-ring{0%,30%,100%{transform:rotate(0)}5%{transform:rotate(10deg)}10%{transform:rotate(-10deg)}15%{transform:rotate(7deg)}20%{transform:rotate(-5deg)}25%{transform:rotate(0)}}
@media (prefers-reduced-motion:reduce){[class^=nb-],[class^=nb-] circle{animation:none!important}}


a{color:inherit;text-decoration:none}
a.card,a.nb{transition:transform 90ms cubic-bezier(.2,.8,.2,1),box-shadow 90ms cubic-bezier(.2,.8,.2,1)}
a.card:hover{transform:translate(-1px,-1px);box-shadow:5px 5px 0 var(--ink)}
a.card:active{transform:translate(4px,4px);box-shadow:0 0 0 var(--ink)}
a:focus-visible{outline:3px solid var(--focus-ring);outline-offset:3px}
.tile{display:flex;flex-direction:column;min-width:0;min-height:0;overflow:hidden;padding:16px 20px}
.h{font:700 34px/38px var(--font-display);letter-spacing:-.01em;text-transform:uppercase;margin:0}
.big{font:700 40px/44px var(--font-display);letter-spacing:-.02em}
.num{font:700 30px/34px var(--font-display);letter-spacing:-.01em}
.mono{font-family:var(--font-mono);font-weight:500}
.tbl{width:100%;border-collapse:collapse}
.tbl th{font:600 14px/20px var(--font-sans);text-align:left;padding:12px 14px;border-bottom:2px solid var(--ink);background:var(--bg-muted)}
.tbl td{padding:0 14px;height:48px;border-bottom:1.5px solid var(--ink);font:400 14px/20px var(--font-sans)}
.tbl tr:last-child td{border-bottom:0}
.tbl.tight td{height:26px}
.seg{display:inline-flex;border:2px solid var(--ink);border-radius:var(--radius-md);overflow:hidden;box-shadow:var(--shadow-sm);background:var(--bg-surface)}
.seg span{padding:7px 14px;font:600 13px/18px var(--font-sans);border-right:2px solid var(--ink)}.seg span:last-child{border-right:0}.seg .on{background:var(--candy-butter)}
.seg a{padding:7px 14px;font:600 13px/18px var(--font-sans);border-right:2px solid var(--ink);color:var(--ink);text-decoration:none}.seg a:hover{background:var(--candy-butter-soft)}.seg a:focus-visible{outline:3px solid var(--focus-ring);outline-offset:3px}
.track{height:16px;border:2px solid var(--ink);border-radius:var(--radius-pill);background:var(--bg-surface);overflow:hidden;display:flex}
.fill{height:100%;transform-origin:left;animation:nb-grow .8s cubic-bezier(.2,.8,.2,1) both}
@keyframes nb-grow{from{transform:scaleX(0)}to{transform:scaleX(1)}}
@keyframes nb-up{from{transform:scaleY(0)}to{transform:scaleY(1)}}
.bar{transform-origin:bottom;animation:nb-up .7s cubic-bezier(.2,.8,.2,1) both}
.ringarc{animation:nb-ringdraw 1s cubic-bezier(.2,.8,.2,1) 1.1s both}
@keyframes nb-ringdraw{from{stroke-dasharray:0 400}}
.pulse{animation:nb-pulse 1.6s ease-in-out infinite}
@keyframes nb-pulse{0%,100%{transform:scale(1);opacity:1}50%{transform:scale(1.5);opacity:.5}}
svg [class^=nb-],svg [class^=nb-] circle{animation-play-state:paused}
.go svg [class^=nb-],.go svg [class^=nb-] circle{animation-play-state:running}
.late svg [class^=nb-]{animation-delay:2.3s}
.pillbtn:focus-visible,.seg span:focus-visible,.toggle:focus-visible{outline:3px solid var(--focus-ring);outline-offset:3px}
@media (prefers-reduced-motion:reduce){.fill,.bar,.ringarc,.pulse{animation:none!important}}
.pillbtn{display:inline-flex;align-items:center;height:30px;padding:0 12px;border:2px solid var(--ink);border-radius:var(--radius-pill);font:600 13px/18px var(--font-sans);box-shadow:var(--shadow-sm);background:var(--bg-surface)}
.rowhl{background:var(--candy-lavender-soft)}


```

## Extra CSS of the Session v2 boards

The 10 Session v2 boards (SessionV2, SessionV2Token, Agent, AgentIdle, SessionNone, LogFiltered, LogExpanded, LogEmpty, LogDebug, LogLoading) embed the same stylesheet as above followed by this block (query box, log rows, level marks, chips, hover card, scroll bars, ...), copied verbatim from the end of the `<style>` block of SessionV2.dc.html.

```css

/* KAK-42 extra css: log, timeline break, range, hover card (see inventory/Session.md) */
.lvl{display:inline-flex;align-items:center;justify-content:center;height:20px;padding:0 8px;border:1.5px solid var(--ink);border-radius:9999px;font:600 11px/16px var(--font-sans);background:var(--bg-muted)}
.lvl.error{background:var(--candy-coral)}.lvl.warning{background:var(--candy-butter)}.lvl.info{background:var(--candy-lavender-soft)}.lvl.debug{background:var(--bg-muted);border-style:dashed;color:var(--ink-secondary)}
.kind{display:inline-block;font:500 11px/16px var(--font-mono);padding:1px 6px;border:1.5px solid var(--ink);border-radius:6px;background:var(--bg-surface);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:100%}
.lrow{display:grid;align-items:center;gap:8px;height:30px;padding:0 8px;border-bottom:1.5px solid var(--bg-muted);font:400 13px/20px var(--font-sans);flex:none}
.lrow .tm{font:500 12px/20px var(--font-mono)}
.lrow .ag{font:500 12px/20px var(--font-mono);display:flex;align-items:center;gap:6px;min-width:0}
.lrow .ag i{width:8px;height:8px;border-radius:50%;border:1.5px solid var(--ink);flex:none}
.lrow .sm{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;min-width:0}
.lrow.error{background:var(--candy-coral-soft)}.lrow.warning{background:var(--candy-butter-soft)}.lrow.debug{color:var(--ink-secondary)}
.lhead{display:grid;align-items:center;gap:8px;height:24px;padding:0 8px;background:var(--bg-muted);border:1.5px solid var(--ink);border-radius:8px;font:600 12px/16px var(--font-sans);flex:none}
.qbox{display:flex;align-items:center;gap:8px;height:36px;padding:0 10px;background:var(--bg-surface);border:2px solid var(--ink);border-radius:8px;font:500 13px/20px var(--font-mono);box-shadow:var(--shadow-sm);min-width:0}
.qk{color:var(--candy-lavender);font-weight:500;filter:brightness(.7)}.qv{color:var(--ink)}.qph{color:var(--ink-secondary)}
.qbox.locked{background:var(--bg-muted);box-shadow:none}
.fchip{display:inline-flex;align-items:center;gap:6px;height:28px;padding:0 10px;border:1.5px solid var(--ink);border-radius:8px;background:var(--candy-butter);font:500 12px/16px var(--font-sans);white-space:nowrap}
.fchip.add{background:var(--bg-muted)}.fchip.lock{background:var(--bg-muted);border-style:dashed}
.lvbtn{display:inline-flex;align-items:center;gap:6px;height:28px;padding:0 10px;border:2px solid var(--ink);border-radius:9999px;background:var(--bg-surface);font:600 12px/16px var(--font-sans);box-shadow:var(--shadow-sm);white-space:nowrap}
.lvbtn i{width:10px;height:10px;border-radius:50%;border:1.5px solid var(--ink)}
.lvbtn.off{box-shadow:none;border-style:dashed;color:var(--ink-secondary);background:var(--bg-canvas)}
.sbar{position:absolute;right:2px;top:0;bottom:0;width:10px;border:1.5px solid var(--ink);border-radius:9999px;background:var(--bg-muted)}
.sbar b{position:absolute;left:0;right:0;border:1.5px solid var(--ink);border-radius:9999px;background:var(--candy-butter);margin:-1.5px}
.brk{position:absolute;top:0;bottom:0;background:repeating-linear-gradient(135deg,transparent 0 4px,#4A443F55 4px 5px);border-left:1.5px dashed var(--ink-secondary);border-right:1.5px dashed var(--ink-secondary)}
.rsel{position:absolute;top:0;bottom:0;background:#8B72FF26;border-left:2px dashed var(--ink);border-right:2px dashed var(--ink)}
.rsel i{position:absolute;top:50%;width:8px;height:22px;margin-top:-11px;background:var(--candy-lavender);border:2px solid var(--ink);border-radius:4px}
.hcard{position:absolute;background:var(--bg-surface);border:2px solid var(--ink);border-radius:12px;box-shadow:var(--shadow-md);padding:10px 12px;z-index:5}
.hcard .r{display:flex;justify-content:space-between;gap:12px;font:400 12px/20px var(--font-sans)}
.hcard .r b{font:500 12px/20px var(--font-mono)}
.skel{height:14px;border-radius:7px;background:var(--bg-muted);border:1.5px solid var(--bg-muted)}
.pill,.seg span,.h,.t-h3,.lvbtn,.fchip{white-space:nowrap}
.xbox{background:var(--bg-surface);border:1.5px solid var(--ink);border-radius:8px;font:500 12px/18px var(--font-mono);padding:8px 10px;position:relative;overflow:hidden}


```
