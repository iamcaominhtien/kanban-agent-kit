# Board Live: Live view

- Source: `source/Live.dc.html`; picture: `boards/Live.png`; rectangles: `boards/Live.rects.json`.

- Canvas size 1440x810 (canvas.json). Shared CSS, fonts, frame and motion rules: `spec/_shared.md`.
- Coordinates below are CSS px from the board's top-left, `[x,y,w,h]`, read from the DOM (getBoundingClientRect).
- Colours are computed values (rgb); the candy palette hex values are in `_shared.md` (`--candy-*`, `--ink` #1C1917, `--bg-canvas` #FFF9F0, `--bg-surface` #FFFDF8, `--bg-muted` #F3ECE0).
- Every text string is copied exactly from the DOM, diacritics kept. Numbers in this board are static sample data in the HTML (no formulas); bar heights and widths are the percentages in the element's inline style (see the `source` file).

## Element tree (hierarchy = nesting; one element per bullet)

- body [0, 0, 1440, 810]; bg: rgb(255, 249, 240)
  - div [0, 0, 1440, 810]; bg: rgb(255, 249, 240); border: 2px solid rgb(28, 25, 23); layout: flex column gap normal
    - div [2, 2, 1436, 32]; bg: rgb(255, 253, 248); padding: 0px 14px; layout: flex row gap 8px
      - i [16, 11, 12, 12]; bg: rgb(255, 122, 89); border: 1px solid rgb(28, 25, 23); radius: 50%
      - i [36, 11, 12, 12]; bg: rgb(255, 216, 107); border: 1px solid rgb(28, 25, 23); radius: 50%
      - i [56, 11, 12, 12]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span.t-body-sm [76, 7, 1296, 20]; text: "Kanban Kit Monitor"; font: Be Vietnam Pro 13px/20px w600 rgb(28, 25, 23)
    - nav.rail [2, 34, 232, 774]; bg: rgb(255, 253, 248); padding: 16px; layout: flex column gap 8px
      - a.nav [18, 50, 198, 44]; link -> Overview.dc.html; text: "Tổng quan"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-home" [32, 60, 24, 24]
      - a.nav [18, 102, 198, 44]; link -> Projects.dc.html; text: "Dự án"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-folder" [32, 112, 24, 24]
      - a.nav [18, 154, 198, 44]; link -> Sessions.dc.html; text: "Lịch sử phiên"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "agent-test-runner" [32, 164, 24, 24]
      - a.nav [18, 206, 198, 44]; link -> Usage.dc.html; text: "Usage & chi phí"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "metric-cost" [32, 216, 24, 24]
      - a.nav [18, 258, 198, 44]; link -> Loaded.dc.html; text: "Đã tải, chưa dùng"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-download" [32, 268, 24, 24]
      - a.nav [18, 310, 198, 44]; link -> Context.dc.html; text: "Start context"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-doc" [32, 320, 24, 24]
      - a.nav [18, 362, 198, 44]; link -> Insights.dc.html; text: "Insights"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "bulb" [32, 372, 24, 24]
      - a.nav.active [18, 414, 198, 44]; link -> Live.dc.html; text: "Live"; bg: rgb(255, 216, 107); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "action-live" [32, 424, 24, 24]
      - a.nav [18, 748, 198, 44]; link -> Settings.dc.html; text: "Cài đặt"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-settings" [32, 758, 24, 24]
    - a [258, 43, 420, 40]; link -> Palette.dc.html
      - input.input [258, 43, 420, 40]; input type=text placeholder="Nhảy tới…" value="" checked=False; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 8px; font: Be Vietnam Pro 14px/20px w400 rgb(28, 25, 23); padding: 0px 12px
      - span.kbd [640.77, 52, 27.23, 18]; text: "⌘K"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 6px; font: JetBrains Mono 11px/16px w500 rgb(28, 25, 23); padding: 0px 6px
    - span.pill.warning [1315.8, 51, 98.2, 24]; text: "Sample data"; bg: rgb(255, 243, 204); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - h1.h [258, 124.5, 65.91, 38]; text: "Live"; font: Space Grotesk 34px/38px w700 rgb(28, 25, 23) ls -0.34px uppercase
    - icon "action-live" [333.91, 118, 44, 44]
    - span.pill.info [258, 185, 104.64, 30]; text: "Đang chạy"; bg: rgb(233, 228, 255); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 6px
      - span.dot [271, 196, 8, 8]; bg: rgb(139, 114, 255); border: 1px solid rgb(28, 25, 23); radius: 50%
    - span.pill.mono [374.64, 188, 65.2, 24]; text: "3f9a21"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: JetBrains Mono 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - span.pill [451.84, 188, 141.28, 24]; text: "⑂ kanban-agent-kit"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - div.card.tile [258, 231, 1156, 112]; bg: rgb(255, 216, 107); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex row gap normal
      - div.num [280, 258, 349.84, 34]; text: "Phiên đang chạy: 3f9a21"; font: Space Grotesk 30px/34px w700 rgb(28, 25, 23) ls -0.3px
      - span.mono [280, 295, 210, 18]; text: "kanban-agent-kit · opus-4"; font: JetBrains Mono 14px/24px w500 rgb(28, 25, 23)
      - span.nb.pillbtn [929.3, 267, 125.63, 40]; text: "3.18M tokens"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 9999px; font: Be Vietnam Pro 15px/18px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap normal
      - span.nb.pillbtn [1066.92, 267, 158.7, 40]; text: "Chi phí: đang tính"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 9999px; font: Be Vietnam Pro 15px/18px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap normal
      - span.nb.pillbtn [1237.63, 267, 154.38, 40]; text: "Thời gian: 1h 10m"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 9999px; font: Be Vietnam Pro 15px/18px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap normal
    - div.card.tile [258, 359, 570, 425]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [280, 377, 526, 24]; text: "Agents đang hoạt động"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div [280, 409, 526, 46]; bg: rgb(233, 228, 255); border: 2px solid rgb(28, 25, 23); radius: 10px; padding: 0px 10px; layout: flex row gap 10px
        - icon "agent-main" [292, 418, 28, 28]
        - span.mono [330, 420, 287.36, 24]; text: "main"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
        - span.pill.info [627.36, 420, 100.64, 24]; text: "Đang chạy"; bg: rgb(233, 228, 255); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
          - span.dot [638.36, 428, 8, 8]; bg: rgb(139, 114, 255); border: 1px solid rgb(28, 25, 23); radius: 50%
        - b.mono [738, 420, 56, 24]; text: "1.60M"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
      - div [280, 461, 526, 46]; bg: rgb(233, 228, 255); border: 2px solid rgb(28, 25, 23); radius: 10px; padding: 0px 10px; layout: flex row gap 10px
        - icon "agent-explorer" [292, 470, 28, 28]
        - span.mono [330, 472, 287.36, 24]; text: "explorer"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
        - span.pill.info [627.36, 472, 100.64, 24]; text: "Đang chạy"; bg: rgb(233, 228, 255); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
          - span.dot [638.36, 480, 8, 8]; bg: rgb(139, 114, 255); border: 1px solid rgb(28, 25, 23); radius: 50%
        - b.mono [738, 472, 56, 24]; text: "0.62M"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
      - icon "agent-tester-writer" [290, 522, 28, 28]
      - span.mono [328, 524, 324.78, 24]; text: "tester-writer"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
      - span.pill.success [662.78, 524, 67.22, 24]; text: "Xong"; bg: rgb(220, 249, 239); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
        - span.dot [673.78, 532, 8, 8]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 50%
      - b.mono [740, 524, 56, 24]; text: "0.41M"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
      - icon "agent-test-runner" [290, 574, 28, 28]
      - span.mono [328, 576, 337.06, 24]; text: "test-runner"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
      - span.pill.danger [675.06, 576, 54.94, 24]; text: "Lỗi"; bg: rgb(255, 228, 220); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
        - span.dot [686.06, 584, 8, 8]; bg: rgb(255, 122, 89); border: 1px solid rgb(28, 25, 23); radius: 50%
      - b.mono [740, 576, 56, 24]; text: "0.24M"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
      - icon "agent-advisor" [290, 626, 28, 28]
      - span.mono [328, 628, 324.78, 24]; text: "advisor"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
      - span.pill.success [662.78, 628, 67.22, 24]; text: "Xong"; bg: rgb(220, 249, 239); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
        - span.dot [673.78, 636, 8, 8]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 50%
      - b.mono [740, 628, 56, 24]; text: "0.31M"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
    - div.card.tile [844, 359, 570, 425]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [866, 377, 138.88, 24]; text: "Sự kiện gần đây"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - span.pill.info [1286.14, 377, 105.86, 24]; text: "Live stream"; bg: rgb(233, 228, 255); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
        - span.dot.pulse [1295.15, 383.01, 11.99, 11.99]; bg: rgb(139, 114, 255); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span.mono [866, 416.5, 70, 24]; text: "06:42:18"; font: JetBrains Mono 13px/24px w500 rgb(74, 68, 63)
      - i [948, 422.5, 12, 12]; bg: rgb(139, 114, 255); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span [972, 416.5, 286.84, 24]; text: "explorer reading src/monitor/stream.ts"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.mono [866, 460.5, 70, 24]; text: "06:41:55"; font: JetBrains Mono 13px/24px w500 rgb(74, 68, 63)
      - i [948, 466.5, 12, 12]; bg: rgb(139, 114, 255); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span [972, 460.5, 186.03, 24]; text: "main thinking (42m total)"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.mono [866, 504.5, 70, 24]; text: "06:40:12"; font: JetBrains Mono 13px/24px w500 rgb(74, 68, 63)
      - i [948, 510.5, 12, 12]; bg: rgb(255, 122, 89); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span [972, 504.5, 388.27, 24]; text: "test-runner hook PostToolUse lint failed (exit code 2)"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.mono [866, 548.5, 70, 24]; text: "06:38:44"; font: JetBrains Mono 13px/24px w500 rgb(74, 68, 63)
      - i [948, 554.5, 12, 12]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span [972, 548.5, 228.31, 24]; text: "tester-writer wrote 4 unit tests"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.mono [866, 592.5, 70, 24]; text: "06:35:09"; font: JetBrains Mono 13px/24px w500 rgb(74, 68, 63)
      - i [948, 598.5, 12, 12]; bg: rgb(255, 216, 107); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span [972, 592.5, 206.09, 24]; text: "main context compact once"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.mono [866, 636.5, 70, 24]; text: "06:31:20"; font: JetBrains Mono 13px/24px w500 rgb(74, 68, 63)
      - i [948, 642.5, 12, 12]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span [972, 636.5, 240.84, 24]; text: "advisor architecture review done"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)

## Icons and stickers used (aria-label names)

- action-live
- agent-advisor
- agent-explorer
- agent-main
- agent-test-runner
- agent-tester-writer
- bulb
- metric-cost
- nav-doc
- nav-download
- nav-folder
- nav-home
- nav-settings

## Where controls lead (href values)

- Context.dc.html
- Insights.dc.html
- Live.dc.html
- Loaded.dc.html
- Overview.dc.html
- Palette.dc.html
- Projects.dc.html
- Sessions.dc.html
- Settings.dc.html
- Usage.dc.html

## Motion and hover
- Hover: `.nb:hover` moves the element by translate(-1px,-1px) and grows the shadow to 5px 5px 0 #1C1917 (90ms, cubic-bezier(.2,.8,.2,1)); `.nav:hover` sets background var(--bg-muted); see `_shared.md`.
- Icon animation classes (`nb-*`) present in this board's markup: nb-hand, nb-live1, nb-live2, nb-needle, nb-rays.
- Reduced motion: transitions off under prefers-reduced-motion (see `_shared.md`).
