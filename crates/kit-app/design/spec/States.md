# Board States: States

- Source: `source/States.dc.html`; picture: `boards/States.png`; rectangles: `boards/States.rects.json`.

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
      - a.nav [18, 414, 198, 44]; link -> Live.dc.html; text: "Live"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "action-live" [32, 424, 24, 24]
      - a.nav [18, 748, 198, 44]; link -> Settings.dc.html; text: "Cài đặt"; border: 2px solid rgba(0, 0, 0, 0); radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-settings" [32, 758, 24, 24]
    - a [258, 43, 420, 40]; link -> Palette.dc.html
      - input.input [258, 43, 420, 40]; input type=text placeholder="Nhảy tới…" value="" checked=False; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 8px; font: Be Vietnam Pro 14px/20px w400 rgb(28, 25, 23); padding: 0px 12px
      - span.kbd [640.77, 52, 27.23, 18]; text: "⌘K"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 6px; font: JetBrains Mono 11px/16px w500 rgb(28, 25, 23); padding: 0px 6px
    - span.pill.warning [1315.8, 51, 98.2, 24]; text: "Sample data"; bg: rgb(255, 243, 204); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - h1.h [258, 118, 256.5, 38]; text: "Các trạng thái"; font: Space Grotesk 34px/38px w700 rgb(28, 25, 23) ls -0.34px uppercase
    - div.t-body [258, 158, 292.33, 24]; text: "12 trạng thái hệ thống và trạng thái biên"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
    - div.card.tile [258, 198, 277, 184.66]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "flower" [376.5, 222.33, 40, 40]
      - div.t-h3 [344.64, 268.33, 103.72, 24]; text: "Dự án trống"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [280, 298.33, 233, 60]; text: "Chưa có phiên nào. Chạy Claude Code trong thư mục dự án rồi quay lại, app tự đọc phiên mới."; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
    - div.card.tile [551, 198, 277, 184.66]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "nav-download" [669.5, 221.33, 40, 40]
      - div.t-h3 [619.53, 267.33, 139.94, 24]; text: "Đang tải 196 MB"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.track [573, 297.33, 233, 16]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); radius: 9999px; layout: flex row gap normal
        - div.fill [575, 299.33, 155.72, 12]; bg: rgb(74, 68, 63)
      - div.t-body-sm [573, 319.33, 233, 40]; text: "133 / 196 MB (68%) · các màn khác vẫn dùng được"; font: Be Vietnam Pro 13px/20px w400 rgb(74, 68, 63)
    - div.card.tile [844, 198, 277, 184.66]; bg: rgb(255, 228, 220); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "state-warn" [962.5, 216, 40, 40]
      - div.t-h3 [902.59, 262, 159.8, 24]; text: "Không thể đọc log"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [866, 292, 233, 41]; text: "Thiếu quyền đọc . Cấp quyền rồi thử lại."; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
        - span.mono [979.81, 294, 109.2, 17]; text: "…/3f9a21.jsonl"; font: JetBrains Mono 13px/20px w500 rgb(28, 25, 23)
      - span.nb.btn.secondary [866, 339, 233, 25.66]; text: "Thử lại"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 16px; layout: flex row gap 8px
    - div.card.tile [1137, 198, 277, 184.66]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "tag" [1255.5, 217.33, 40, 40]
      - div.t-h3 [1202.53, 263.33, 145.94, 24]; text: "Không có dữ liệu"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [1159, 293.33, 233, 40]; text: "Claude Code bản này không ghi trường đó:"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - span.pill.mono [1178.09, 339.33, 194.81, 24]; text: "not recorded in v2.1.181"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: JetBrains Mono 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - div.card.tile [258, 398.66, 277, 184.67]; bg: rgb(255, 228, 220); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "metric-effort" [376.5, 440.98, 40, 40]
      - div.t-h3 [337.89, 486.98, 117.22, 24]; text: "Vượt giới hạn"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - b.mono [311, 516.98, 171, 24]; text: "27.9k / 25k (+2.9k)"; font: JetBrains Mono 15px/24px w500 rgb(28, 25, 23)
    - div.card.tile [551, 398.66, 277, 184.67]; bg: rgb(255, 243, 204); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "state-pending" [669.5, 432.98, 40, 40]
      - div.t-h3 [615.53, 478.98, 147.94, 24]; text: "Chi phí đang tính"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [573, 508.98, 233, 40]; text: "Phiên 3f9a21 · ước tính ~$2.41, chưa tính vào tổng"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
    - div.card.tile [844, 398.66, 277, 184.67]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "action-filter" [962.5, 416.66, 40, 40]
      - div.t-h3 [901.16, 462.66, 162.69, 24]; text: "Không khớp bộ lọc"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [866, 492.66, 233, 40]; text: "docs-site có 14 phiên, không phiên nào khớp "Lỗi"."; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - span.nb.btn.secondary [866, 538.66, 233, 26.67]; text: "Xóa bộ lọc để xem lại"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 16px; layout: flex row gap 8px
    - div.card.tile [1137, 398.66, 277, 184.67]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "kind-hook" [1255.5, 425.98, 40, 40]
      - div.t-h3 [1216.69, 471.98, 117.63, 24]; text: "Hook thất bại"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - span.mono [1205.3, 501.98, 140.41, 24]; text: "PostToolUse · lint"; font: JetBrains Mono 13px/24px w500 rgb(28, 25, 23)
      - span.pill.danger.mono [1224.89, 531.98, 101.2, 24]; text: "exit code 2"; bg: rgb(255, 122, 89); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: JetBrains Mono 12px/16px w500 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - div.card.tile [258, 599.33, 277, 184.67]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "metric-thinking" [376.5, 617.33, 40, 40]
      - div.t-h3 [333.36, 663.33, 126.28, 24]; text: "Insights, AI tắt"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [280, 693.33, 233, 40]; text: "Satisfaction và kết quả task đang ẩn. Bật phân tích AI trong Settings."; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - span.nb.btn.secondary [280, 739.33, 233, 26.67]; text: "Mở Settings"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 16px; layout: flex row gap 8px
    - div.card.tile [551, 599.33, 277, 184.67]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "state-pending" [669.5, 633.66, 40, 40]
      - div.t-h3 [619.44, 679.66, 140.13, 24]; text: "Chưa có nhãn AI"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [573, 709.66, 233, 40]; text: "24 trong 112 phiên chưa gắn nhãn. Tỉ lệ chỉ tính trên 88 phiên đã gắn."; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
    - div.card.tile [844, 599.33, 277, 184.67]; bg: rgb(255, 243, 204); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "action-turn-off" [962.5, 623.66, 40, 40]
      - div.t-h3 [899.48, 669.66, 166.03, 24]; text: "Đã tắt, chờ quét lại"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [866, 699.66, 233, 60]; text: "Start context 24.5k là số dự kiến. Số đo thật cập nhật ở lần quét sau lượt đầu tiên."; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
    - div.card.tile [1137, 599.33, 277, 184.67]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap 6px
      - icon "agent-main" [1255.5, 633.66, 40, 40]
      - div.t-h3 [1189.19, 679.66, 172.61, 24]; text: "Chưa có phiên chạy"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div.t-body-sm [1159, 709.66, 233, 40]; text: "Live hiện trống tới khi có Claude Code chạy ở một dự án."; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)

## Icons and stickers used (aria-label names)

- action-filter
- action-live
- action-turn-off
- agent-main
- agent-test-runner
- bulb
- flower
- kind-hook
- metric-cost
- metric-effort
- metric-thinking
- nav-doc
- nav-download
- nav-folder
- nav-home
- nav-settings
- state-pending
- state-warn
- tag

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
- Icon animation classes (`nb-*`) present in this board's markup: nb-dots, nb-gauge, nb-hand, nb-live1, nb-live2, nb-rays, nb-sway.
- Reduced motion: transitions off under prefers-reduced-motion (see `_shared.md`).
