# Board Insights: Insights

- Source: `source/Insights.dc.html`; picture: `boards/Insights.png`; rectangles: `boards/Insights.rects.json`.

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
      - a.nav.active [18, 362, 198, 44]; link -> Insights.dc.html; text: "Insights"; bg: rgb(255, 216, 107); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "bulb" [32, 372, 24, 24]
      - a.nav [18, 414, 198, 44]; link -> Live.dc.html; text: "Live"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "action-live" [32, 424, 24, 24]
      - a.nav [18, 748, 198, 44]; link -> Settings.dc.html; text: "Cài đặt"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-settings" [32, 758, 24, 24]
    - a [258, 43, 420, 40]; link -> Palette.dc.html
      - input.input [258, 43, 420, 40]; input type=text placeholder="Nhảy tới…" value="" checked=False; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 8px; font: Be Vietnam Pro 14px/20px w400 rgb(28, 25, 23); padding: 0px 12px
      - span.kbd [640.77, 52, 27.23, 18]; text: "⌘K"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 6px; font: JetBrains Mono 11px/16px w500 rgb(28, 25, 23); padding: 0px 6px
    - span.pill.warning [1315.8, 51, 98.2, 24]; text: "Sample data"; bg: rgb(255, 243, 204); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - h1.h [258, 124.5, 143.63, 38]; text: "Insights"; font: Space Grotesk 34px/38px w700 rgb(28, 25, 23) ls -0.34px uppercase
    - icon "bulb" [411.63, 118, 44, 44]
    - div.t-body [258, 171, 355.95, 24]; text: "Phân tích hiệu suất · 112 phiên · 88 đã gắn nhãn AI"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
    - div.card.tile [258, 211, 277, 278.5]; bg: rgb(255, 216, 107); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [280, 229, 233, 24]; text: "Automation"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.big [280, 391.5, 233, 60]; text: "64%"; font: Space Grotesk 56px/60px w700 rgb(28, 25, 23) ls -1.12px
      - span.t-body-sm [280, 451.5, 233, 20]; text: "lượt không do người gõ"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
    - div.card.tile [551, 211, 277, 278.5]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [573, 229, 233, 24]; text: "Friction score"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - span.big [573, 375.5, 56.69, 71]; text: "18"; font: Space Grotesk 56px/60px w700 rgb(28, 25, 23) ls -1.12px
      - span.t-body [633.14, 415.5, 37.06, 19]; text: "/ 100"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.pill.success [573, 447.5, 67.23, 24]; text: "● Thấp"; bg: rgb(220, 249, 239); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - div.card.tile [844, 211, 277, 278.5]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [866, 229, 233, 24]; text: "Ended cleanly"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.big [866, 262.5, 233, 60]; text: "88%"; font: Space Grotesk 56px/60px w700 rgb(28, 25, 23) ls -1.12px
      - span.t-body-sm [866, 322.5, 233, 20]; text: "99 / 112 phiên"; font: Be Vietnam Pro 13px/20px w400 rgb(74, 68, 63)
      - div [866, 352.5, 233, 35]; border: 2px dashed rgb(28, 25, 23); padding: 8px 0px 0px
        - span.pillbtn [866, 363.5, 108.44, 24]; text: "✦ AI estimate"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 9999px; font: Be Vietnam Pro 12px/18px w600 rgb(28, 25, 23); padding: 0px 12px; layout: inline-flex row gap normal
      - span.t-body-sm [866, 391.5, 233, 40]; text: "Kết quả task: 71% hoàn thành · 19% một phần · 10% bỏ dở"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - span.t-body-sm [866, 431.5, 233, 40]; text: "trên 88 phiên đã gắn nhãn · khớp 82% với 50 nhãn gắn tay"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
    - div.card.tile [1137, 211, 277, 278.5]; bg: rgb(139, 114, 255); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [1159, 229, 106.14, 24]; text: "Satisfaction"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - span.pillbtn [1159, 253, 108.44, 24]; text: "✦ AI estimate"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 9999px; font: Be Vietnam Pro 12px/18px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap normal
      - span.t-body-sm [1159, 299.5, 233, 60]; text: "trên 88 phiên đã gắn nhãn · khớp 86% với 50 nhãn gắn tay · 27% trung tính"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - span.pill.success [1159, 365.5, 113.95, 30]; text: "61% satisfied"; bg: rgb(92, 225, 184); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 14px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
      - span.pill.danger [1159, 403.5, 140, 30]; text: "9% disappointed"; bg: rgb(255, 122, 89); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 14px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
      - span.pill.danger [1159, 441.5, 87.27, 30]; text: "3% angry"; bg: rgb(255, 122, 89); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 14px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - div.card.tile [258, 505.5, 667.66, 278.5]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [280, 523.5, 623.66, 24]; text: "Used vs loaded"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - span [280, 557.5, 37.09, 24]; text: "Skills"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.t-body-sm [854.28, 557.5, 49.38, 24]; text: "17 of 24"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - div.track [280, 581.5, 623.66, 16]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); radius: 9999px; layout: flex row gap normal
        - div.fill [282, 583.5, 433.75, 12]; bg: rgb(74, 68, 63)
      - span [280, 607.5, 90.7, 24]; text: "MCP servers"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.t-body-sm [866.5, 607.5, 37.16, 24]; text: "4 of 5"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - div.track [280, 631.5, 623.66, 16]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); radius: 9999px; layout: flex row gap normal
        - div.fill [282, 633.5, 495.72, 12]; bg: rgb(74, 68, 63)
      - span [280, 657.5, 51.8, 24]; text: "Plugins"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.t-body-sm [868.34, 657.5, 35.31, 24]; text: "7 of 8"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - div.track [280, 681.5, 623.66, 16]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); radius: 9999px; layout: flex row gap normal
        - div.fill [282, 683.5, 539.09, 12]; bg: rgb(74, 68, 63)
    - div.card.tile [941.66, 505.5, 472.34, 278.5]; bg: rgb(92, 225, 184); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - icon "flower" [963.66, 523.5, 84, 84]
      - span.t-h3 [963.66, 688, 428.34, 24]; text: "Tín hiệu nổi bật"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - li [981.66, 718, 410.34, 24]; text: "Automation tăng +8% tuần này"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - li [981.66, 742, 410.34, 24]; text: "9 mục chưa dùng tốn 6.9k tokens"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)

## Icons and stickers used (aria-label names)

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
