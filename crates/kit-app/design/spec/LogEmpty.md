# Board LogEmpty: Log: no result

- Source: `source/LogEmpty.dc.html`; picture: `boards/LogEmpty.png`; rectangles: `boards/LogEmpty.rects.json`.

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
      - a.nav.active [18, 154, 198, 44]; link -> Sessions.dc.html; text: "Lịch sử phiên"; bg: rgb(255, 216, 107); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "agent-test-runner" [32, 164, 24, 24]
      - a.nav [18, 206, 198, 44]; link -> Usage.dc.html; text: "Usage & chi phí"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "metric-cost" [32, 216, 24, 24]
      - a.nav [18, 258, 198, 44]; link -> Loaded.dc.html; text: "Đã tải, chưa dùng"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-download" [32, 268, 24, 24]
      - a.nav [18, 310, 198, 44]; link -> Context.dc.html; text: "Start context"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-doc" [32, 320, 24, 24]
      - a.nav [18, 362, 198, 44]; link -> Insights.dc.html; text: "Insights"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "bulb" [32, 372, 24, 24]
      - a.nav [18, 414, 198, 44]; link -> Live.dc.html; text: "Live"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "action-live" [32, 424, 24, 24]
      - a.nav [18, 748, 198, 44]; link -> Settings.dc.html; text: "Cài đặt"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-settings" [32, 758, 24, 24]
    - a [258, 43, 420, 40]; link -> Palette.dc.html
      - input.input [258, 43, 420, 40]; input type=text placeholder="Nhảy tới…" value="" checked=False; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 8px; font: Be Vietnam Pro 14px/20px w400 rgb(28, 25, 23); padding: 0px 12px
      - span.kbd [640.77, 52, 27.23, 18]; text: "⌘K"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 6px; font: JetBrains Mono 11px/16px w500 rgb(28, 25, 23); padding: 0px 6px
    - span.pill.warning [1315.8, 51, 98.2, 24]; text: "Sample data"; bg: rgb(255, 243, 204); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - div.t-body-sm [258, 118, 1156, 21]; text: "/"; font: Be Vietnam Pro 13px/20px w600 rgb(28, 25, 23)
      - a [258, 120, 99.31, 16]; link -> Sessions.dc.html; text: "← Lịch sử phiên"; font: Be Vietnam Pro 13px/20px w600 rgb(28, 25, 23)
      - span.mono [376.14, 120, 46.81, 17]; text: "bb4592"; font: JetBrains Mono 13px/20px w500 rgb(28, 25, 23)
    - div.card.tile [258, 151, 1156, 74]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 0px 20px; layout: flex row gap 16px
      - div.t-h3 [280, 166, 170, 24]; text: "Agent timeline"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [280, 190, 170, 20]; text: "02:10 → 04:35 · 8 agents"; font: Be Vietnam Pro 12px/20px w400 rgb(28, 25, 23)
      - div [466, 173, 760, 3]; bg: rgb(139, 114, 255); border: 1px solid rgb(28, 25, 23); radius: 2px
      - div [471.09, 177, 148.59, 6]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 3px
      - div [481.39, 185, 55.59, 6]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 3px
      - div [634.39, 193, 8.8, 6]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 3px
      - div [692.89, 177, 129.59, 6]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 3px
      - div [714.89, 185, 62.19, 6]; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 3px
      - div [911.19, 193, 117.09, 6]; bg: rgb(255, 122, 89); border: 1px solid rgb(28, 25, 23); radius: 3px
      - div [1119.89, 177, 106.09, 6]; bg: rgb(139, 114, 255); border: 1px solid rgb(28, 25, 23); radius: 3px
      - div.brk [868.59, 173, 28, 30]; bg: rgba(0, 0, 0, 0) + repeating-linear-gradient(135deg, rgba(0, 0, 0, 0) 0px, rgba(0, 0, 0, 0) 4px, rgba(74, 68, 63, 0.333) 4px, rgba(74, 68, 63, 0.333) 5px)
      - span.seg [1259.45, 170, 132.55, 36]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 12px; layout: flex row gap normal
        - span.on [1261.45, 172, 62, 32]; text: "Time"; bg: rgb(255, 216, 107); font: Be Vietnam Pro 13px/18px w600 rgb(28, 25, 23); padding: 7px 14px
        - span [1323.45, 172, 66.55, 32]; text: "Token"; font: Be Vietnam Pro 13px/18px w600 rgb(28, 25, 23); padding: 7px 14px
    - div.card.tile [258, 237, 1156, 547]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [280, 258, 99.39, 24]; text: "Log sự kiện"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - span.mono [389.39, 258, 78, 24]; text: "0 / 48 210"; font: JetBrains Mono 13px/24px w500 rgb(28, 25, 23)
      - span.lvbtn.off [826.44, 256, 80.88, 28]; text: "error 0"; bg: rgb(255, 249, 240); border: 2px dashed rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(74, 68, 63); padding: 0px 10px; layout: flex row gap 6px
        - i [838.44, 265, 10, 10]; bg: rgb(255, 122, 89); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span.lvbtn.off [917.31, 256, 99.53, 28]; text: "warning 0"; bg: rgb(255, 249, 240); border: 2px dashed rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(74, 68, 63); padding: 0px 10px; layout: flex row gap 6px
        - i [929.31, 265, 10, 10]; bg: rgb(255, 216, 107); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span.lvbtn.off [1026.84, 256, 73.94, 28]; text: "info 0"; bg: rgb(255, 249, 240); border: 2px dashed rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(74, 68, 63); padding: 0px 10px; layout: flex row gap 6px
        - i [1038.84, 265, 10, 10]; bg: rgb(139, 114, 255); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span.lvbtn.off [1110.78, 256, 130.81, 28]; text: "debug 2 341 ẩn"; bg: rgb(255, 249, 240); border: 2px dashed rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(74, 68, 63); padding: 0px 10px; layout: flex row gap 6px
        - i [1122.78, 265, 10, 10]; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 50%
      - span [1251.59, 260, 1.5, 20]; bg: rgb(28, 25, 23)
      - span.t-body-sm [1263.09, 260, 72.91, 20]; text: "Hiện debug"; font: Be Vietnam Pro 13px/20px w600 rgb(28, 25, 23)
      - input.toggle [1346, 257, 46, 26]; input type=checkbox placeholder="" value="on" checked=False; bg: rgb(243, 236, 224); border: 2px solid rgb(28, 25, 23); radius: 9999px; font: Arial 13.3333px/normal w400 rgb(0, 0, 0)
      - div.qbox [280, 293, 845.55, 36]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 8px; padding: 0px 10px; layout: flex row gap 8px
        - icon "action-filter" [292, 302, 18, 18]
        - span.qk [318, 302, 46.81, 17]; text: "agent:"; font: JetBrains Mono 13px/20px w500 rgb(139, 114, 255)
        - span.qv [364.81, 302, 78, 17]; text: "kk-advisor"; font: JetBrains Mono 13px/20px w500 rgb(28, 25, 23)
        - span.qk [450.81, 302, 46.81, 17]; text: "level:"; font: JetBrains Mono 13px/20px w500 rgb(139, 114, 255)
        - span.qv [497.63, 302, 39, 17]; text: "error"; font: JetBrains Mono 13px/20px w500 rgb(28, 25, 23)
        - span.qk [544.63, 302, 39, 17]; text: "tool:"; font: JetBrains Mono 13px/20px w500 rgb(139, 114, 255)
        - span.qv [583.63, 302, 31.2, 17]; text: "Bash"; font: JetBrains Mono 13px/20px w500 rgb(28, 25, 23)
      - span.fchip.add [1133.55, 297, 65.05, 28]; text: "agent ▾"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 8px; font: Be Vietnam Pro 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
      - span.fchip.add [1206.59, 297, 55.45, 28]; text: "kind ▾"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 8px; font: Be Vietnam Pro 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
      - span.fchip.add [1270.05, 297, 121.95, 28]; text: "tool · skill · MCP ▾"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 8px; font: Be Vietnam Pro 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
      - span.fchip. [280, 337, 141.81, 28]; text: "agent: kk-advisor"; bg: rgb(255, 216, 107); border: 1px solid rgb(28, 25, 23); radius: 8px; font: Be Vietnam Pro 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
        - span.mono [403.61, 343, 7.2, 16]; text: "×"; font: JetBrains Mono 12px/16px w500 rgb(28, 25, 23)
      - span.fchip. [429.81, 337, 98.06, 28]; text: "level: error"; bg: rgb(255, 216, 107); border: 1px solid rgb(28, 25, 23); radius: 8px; font: Be Vietnam Pro 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
        - span.mono [509.67, 343, 7.2, 16]; text: "×"; font: JetBrains Mono 12px/16px w500 rgb(28, 25, 23)
      - span.fchip. [535.88, 337, 94.48, 28]; text: "tool: Bash"; bg: rgb(255, 216, 107); border: 1px solid rgb(28, 25, 23); radius: 8px; font: Be Vietnam Pro 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
        - span.mono [612.16, 343, 7.2, 16]; text: "×"; font: JetBrains Mono 12px/16px w500 rgb(28, 25, 23)
      - span.fchip.add [1306.36, 337, 85.64, 28]; text: "Xoá bộ lọc"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 8px; font: Be Vietnam Pro 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
      - div [280, 377, 1112, 363]; border: 2px dashed rgb(74, 68, 63); radius: 12px; layout: flex column gap 8px
        - icon "flower" [808, 445.5, 56, 56]
        - div.t-h2 [679.23, 509.5, 313.52, 30]; text: "Không có sự kiện nào khớp"; font: Space Grotesk 24px/30px w700 rgb(28, 25, 23)
        - div.t-body-sm [576, 547.5, 520, 40]; text: "agent kk-advisor chưa có sự kiện error nào dùng tool Bash. Thử bỏ một điều kiện, hoặc xem cả phiên."; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
        - span.btn.secondary.nb [694.06, 601.5, 125.19, 36]; text: "Bỏ tool:Bash"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 16px; layout: flex row gap 8px
        - span.btn.tint-butter.nb [831.25, 601.5, 146.69, 36]; text: "Xoá toàn bộ lọc"; bg: rgb(255, 216, 107); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 16px; layout: flex row gap 8px
        - div.t-body-sm [597.75, 651.5, 476.5, 20]; text: "Debug đang ẩn: 2 341 sự kiện debug không được tính."; font: Be Vietnam Pro 12px/20px w400 rgb(74, 68, 63)
          - span [910.03, 653.5, 164.22, 15]; text: "Bật debug để tìm cả chúng."; font: Be Vietnam Pro 12px/20px w600 rgb(28, 25, 23)
      - div.t-body-sm [280, 746, 1112, 20]; text: "0 sự kiện khớp"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)

## Icons and stickers used (aria-label names)

- action-filter
- action-live
- agent-test-runner
- bulb
- flower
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
- Icon animation classes (`nb-*`) present in this board's markup: nb-hand, nb-live1, nb-live2, nb-rays, nb-sway.
- Reduced motion: transitions off under prefers-reduced-motion (see `_shared.md`).
