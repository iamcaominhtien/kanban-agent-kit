# Board Settings: Settings

- Source: `source/Settings.dc.html`; picture: `boards/Settings.png`; rectangles: `boards/Settings.rects.json`.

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
      - a.nav.active [18, 748, 198, 44]; link -> Settings.dc.html; text: "Cài đặt"; bg: rgb(255, 216, 107); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap 12px
        - icon "nav-settings" [32, 758, 24, 24]
    - a [258, 43, 420, 40]; link -> Palette.dc.html
      - input.input [258, 43, 420, 40]; input type=text placeholder="Nhảy tới…" value="" checked=False; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 8px; font: Be Vietnam Pro 14px/20px w400 rgb(28, 25, 23); padding: 0px 12px
      - span.kbd [640.77, 52, 27.23, 18]; text: "⌘K"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 6px; font: JetBrains Mono 11px/16px w500 rgb(28, 25, 23); padding: 0px 6px
    - span.pill.warning [1315.8, 51, 98.2, 24]; text: "Sample data"; bg: rgb(255, 243, 204); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: flex row gap 6px
    - h1.h [258, 124.5, 122.61, 38]; text: "Cài đặt"; font: Space Grotesk 34px/38px w700 rgb(28, 25, 23) ls -0.34px uppercase
    - icon "nav-settings" [390.61, 118, 44, 44]
    - div.card.tile [258, 185, 570, 318]; bg: rgb(255, 216, 107); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [280, 203, 526, 24]; text: "Start context & Phiên"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div [280, 245, 164.7, 24]; text: "Giới hạn start-context"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.input [616, 237, 190, 40]; text: "25,000"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 8px; font: Be Vietnam Pro 14px/20px w400 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap normal
        - span.t-body-sm [749.88, 247, 42.13, 20]; text: "tokens"; font: Be Vietnam Pro 13px/20px w400 rgb(74, 68, 63)
      - div [280, 289, 119.48, 24]; text: "Cảnh báo ở mức"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.input [616, 281, 190, 40]; text: "90%"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 8px; font: Be Vietnam Pro 14px/20px w400 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap normal
      - div [280, 323, 154.06, 24]; text: "Ẩn phiên sandbox"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - div.t-body-sm [280, 347, 154.06, 20]; text: "Đang ẩn 278 / 641 phiên"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - input.toggle [760, 332, 46, 26]; input type=checkbox placeholder="" value="on" checked=True; bg: rgb(92, 225, 184); border: 2px solid rgb(28, 25, 23); radius: 9999px; font: Arial 13.3333px/normal w400 rgb(0, 0, 0)
      - div [280, 377, 217.11, 24]; text: "Gộp worktree theo repository"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - input.toggle [760, 376, 46, 26]; input type=checkbox placeholder="" value="on" checked=True; bg: rgb(92, 225, 184); border: 2px solid rgb(28, 25, 23); radius: 9999px; font: Arial 13.3333px/normal w400 rgb(0, 0, 0)
    - div.card.tile [844, 185, 570, 318]; bg: rgb(139, 114, 255); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [866, 203, 526, 24]; text: "Phân tích AI"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div [866, 235, 324.91, 25]; text: "Cho phép phân tích AI"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
        - span.pill [1039.02, 236, 101.56, 24]; text: "Mặc định: tắt"; bg: rgb(243, 236, 224); border: 1px solid rgb(28, 25, 23); radius: 9999px; font: Be Vietnam Pro 12px/16px w600 rgb(28, 25, 23); padding: 0px 10px; layout: inline-flex row gap 6px
      - div.t-body-sm [866, 260, 324.91, 20]; text: "Lần chạy gần nhất: 13 thg 12, 88 / 112 phiên có nhãn"; font: Be Vietnam Pro 13px/20px w400 rgb(28, 25, 23)
      - input.toggle [1346, 244.5, 46, 26]; input type=checkbox placeholder="" value="on" checked=True; bg: rgb(92, 225, 184); border: 2px solid rgb(28, 25, 23); radius: 9999px; font: Arial 13.3333px/normal w400 rgb(0, 0, 0)
      - div.inner [866, 288, 526, 98]; text: "Mỗi lần chạy, một AI đọc tin nhắn của anh một lần và chỉ lưu nhãn, độ tin cậy và dấu vân tay. Không lưu nội dung. Anh thấy chi phí ước tính trước khi chạy."; bg: rgb(255, 253, 248); border: 1px solid rgb(28, 25, 23); radius: 12px; font: Be Vietnam Pro 14px/24px w400 rgb(28, 25, 23); padding: 12px
      - span.pillbtn [866, 394, 143.36, 30]; text: "Model: haiku-5-5"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 9999px; font: Be Vietnam Pro 13px/18px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap normal
    - div.card.tile [258, 519, 570, 265]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [280, 537, 526, 24]; text: "Dữ liệu & Giá"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div [280, 579, 114, 24]; text: "Bảng giá model"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.pillbtn [584.39, 575, 146.59, 30]; text: "Cập nhật 12/2026"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 9999px; font: Be Vietnam Pro 13px/18px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap normal
      - span.nb.btn.secondary [738.98, 575, 67.02, 32]; text: "Xem"; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 12px; font: Be Vietnam Pro 14px/20px w600 rgb(28, 25, 23); padding: 0px 16px; layout: flex row gap 8px
      - div [280, 623, 77.63, 24]; text: "Vị trí index"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.input [536, 615, 270, 40]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 8px; padding: 0px 12px; layout: flex row gap normal
        - span.mono [550, 625, 226.2, 20]; text: "~/.claude/kanban-kit/index.db"; font: JetBrains Mono 13px/20px w500 rgb(28, 25, 23)
    - div.card.tile [844, 519, 570, 265]; bg: rgb(255, 253, 248); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 4px 4px 0px 0px; radius: 16px; padding: 16px 20px; layout: flex column gap normal
      - span.t-h3 [866, 537, 526, 24]; text: "Giao diện & Chuyển động"; font: Space Grotesk 18px/24px w600 rgb(28, 25, 23)
      - div [866, 579, 109.56, 24]; text: "Reduce motion"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - input.toggle [1346, 578, 46, 26]; input type=checkbox placeholder="" value="on" checked=False; bg: rgb(243, 236, 224); border: 2px solid rgb(28, 25, 23); radius: 9999px; font: Arial 13.3333px/normal w400 rgb(0, 0, 0)
      - div [866, 623, 49.88, 24]; text: "Theme"; font: Be Vietnam Pro 15px/24px w400 rgb(28, 25, 23)
      - span.pillbtn [1279.08, 620, 112.92, 30]; text: "Paper Cream"; bg: rgb(255, 216, 107); border: 2px solid rgb(28, 25, 23); shadow: rgb(28, 25, 23) 2px 2px 0px 0px; radius: 9999px; font: Be Vietnam Pro 13px/18px w600 rgb(28, 25, 23); padding: 0px 12px; layout: flex row gap normal

## Icons and stickers used (aria-label names)

- action-live
- agent-test-runner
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
- Icon animation classes (`nb-*`) present in this board's markup: nb-hand, nb-live1, nb-live2, nb-rays.
- Reduced motion: transitions off under prefers-reduced-motion (see `_shared.md`).
