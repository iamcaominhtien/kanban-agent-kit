# Giải pháp cho bộ kit: agent hỏi xin phép thay vì làm nốt việc (KAK-9)

**Ràng buộc:** không có kinh phí chạy thử mô hình hàng loạt.
- Giải pháp này là **tinh chỉnh prompt**, dựa trên số đo của hãng và lập luận, không dựa trên thử nghiệm của mình.
- Phần "đo" chỉ gồm việc miễn phí: đọc transcript có sẵn, không gọi mô hình.

## Kit nên cung cấp 3 thứ

1. **Tùy chọn "làm cho xong" (một đoạn quy tắc)**, bật hoặc tắt trong TUI, kèm lời giải thích.
   - Nội dung:
     - Làm hết việc trong phạm vi rồi mới báo.
     - Chỉ hỏi khi có hành động không hoàn tác, lựa chọn thật, hoặc thông tin chỉ người dùng có.
     - "Xong" phải kèm bằng chứng cho từng yêu cầu.
     - Chữ "full, all, every" là phạm vi: ghi nó bằng lời người dùng thành một yêu cầu trước khi bắt đầu.
   - Văn bản đầy đủ: `11-finish-your-own-work.md`, mục 8, khoảng 598 token.
   - Người dùng chọn mức khi bật: cho mọi repo của họ (mức user) hoặc cho một repo (mức project).
   - Mặc định **tắt**, vì chưa chứng minh được tác dụng. Lời giải thích nói thẳng điều này.
2. **Tùy chọn "kiểm tra cuối lượt bằng model nhỏ"**, bật hoặc tắt trong TUI.
   - Cách hoạt động: mỗi khi agent định kết thúc lượt, một model nhỏ rẻ (Haiku) đọc tin nhắn cuối. Nếu đó là kiểu hỏi xin phép thừa thì agent bị đẩy làm tiếp. Nếu không thì cho qua.
   - Cơ chế này có sẵn trong Claude Code (hook Stop loại `prompt`, tùy chọn `model`). Kit chỉ cài một mục cấu hình.
   - Nó bắt được:
     - B1: hỏi xin phép làm việc đã thuộc phạm vi.
     - B3: viện cớ "lớn, tốn công".
     - B4: danh sách "chưa kiểm chứng" trơ trọi.
   - Nó không bắt được B2 tốt, vì model nhỏ chỉ thấy tin nhắn cuối, không thấy chữ "full" anh nói trước đó.
   - Thiên về cho qua: nghi ngờ thì cho qua, nên nhầm lẫn lớn nhất chỉ là một vòng làm tiếp thừa, và nhầm kiểu bỏ sót chỉ là quay lại hiện trạng.
   - Chi phí: một lần gọi model nhỏ mỗi lượt kết thúc (chưa đo tổng), thêm vài giây chờ.
   - Mặc định **tắt**. Nội dung prompt kiểm tra: `11-finish-your-own-work.md`, mục 10.
3. **Gợi ý effort theo loại việc** (thuộc KAK-7).
   - Việc cần xuyên suốt, nhiều bước, phải xong hẳn: effort Anthropic khuyến nghị (`high`). Việc nhỏ: có thể thấp hơn.
   - Cơ sở: Anthropic nói dừng sớm hay gặp hơn ở `low` và `medium`. Số của mình (Opus: 10,2% ở medium, 2,6% ở high) còn lẫn loại dự án nên chỉ là dấu hiệu.

## Một quyết định cho người làm kit

**Giao đoạn quy tắc (thứ 1) bằng cách nào?**

| Cách | Ưu | Nhược |
|---|---|---|
| **A. Khối có đánh dấu trong `CLAUDE.md`** | README của kit đã dự kiến ("CLAUDE.md snippet"); người dùng thấy và sửa được; `CLAUDE.md` được nạp tự động | Hiện kit cam kết không ghi file `CLAUDE.md` (lệnh `memory` chỉ đọc, có test kiểm). Phải đổi cam kết đó, và làm đủ an toàn: chỉ sửa đúng khối của kit, sao lưu, ghi manifest |
| **B. Hook `SessionStart` chèn đoạn text vào đầu phiên** | Dùng được hạ tầng cài hook có sẵn; không đụng `CLAUDE.md`; gỡ sạch | Người dùng không thấy chữ đó trong file nào; chưa biết chữ chèn bằng hook có được model coi trọng như `CLAUDE.md` không |

- Tôi nghiêng về A, vì đúng hướng README đã vạch và người dùng kiểm soát được nội dung.
- Với thứ 2: bộ cài hiện chỉ hỗ trợ hook loại `command`; thiết kế ghi loại `prompt` là "chưa làm, có chủ đích". Cần mở thêm loại này, một thay đổi nhỏ nhưng là thay đổi của kit.

## Làm thêm khi cần

- **Lệnh đọc transcript của chính người dùng** (miễn phí, không gọi mô hình), như `context` và `memory` đang làm: liệt kê một mẫu các lượt kết thúc có kiểu hỏi xin phép để người dùng tự xem là "thừa" hay "chính đáng".
- **Tùy chọn "ownership"** (công tắc trong TUI, mặc định tắt): chỉ cho người muốn agent tái cấu trúc ở repo của chính họ (mô tả hành vi ở phụ lục).

## Kỳ vọng và độ tin cậy

- **Chưa có giải pháp nào được chứng minh.** Kit nên giao nó như một lựa chọn thử; người dùng tự xem có đỡ không.
- Bản thử của mình: đoạn quy tắc chưa thấy tác dụng. Chỉ khoảng 3 ví dụ có thể thay đổi, nên chưa kết luận được "vô dụng".
- Anthropic tự đo: số phiên dừng dở giảm còn khoảng một nửa, token đầu ra tăng khoảng 30%, nhưng không xử lý kiểu "liệt kê việc còn lại rồi dừng". Thứ 2 nhắm vào đúng khoảng trống này.
- Kiểm tra bằng model nhỏ chưa được thử. Hook từ khóa của mình sai 6 trên 10 lần; model nhỏ sẽ tốt hơn từ khóa, nhưng chưa biết hơn bao nhiêu.
- Mặt trái đã thấy: với đoạn quy tắc của mình, agent cứ làm tiếp ở 5/12 lần lẽ ra phải hỏi (baseline 2/12). Là lý do mặc định tắt, và lý do ba điều kiện hỏi trong đoạn quy tắc phải rõ.

## Không làm

- **Hook chặn theo từ khóa.** Hướng tệ nhất: chặn nhầm khoảng 6 trên 10 lần. Thay bằng model nhỏ (thứ 2).
- **Subagent `kk-reviewer` làm bước kiểm tra.** Nó không tự chạy, chỉ chạy một lần ở cuối. Thay bằng thứ 2.
- **Đưa câu "chủ sở hữu" vào thứ 1.** Nó làm agent tái cấu trúc nhiều hơn, không làm nó làm xong.

## Phụ lục

### Vì sao agent làm vậy (tóm tắt)
- Quy tắc trong `CLAUDE.md` đã được nạp mà vẫn xảy ra (4 ca, 2 phiên).
- Effort `medium` có tỉ lệ cao hơn `high` ở Opus, nhưng lẫn cả câu hỏi chính đáng.
- Tool `wrap_up` của app: chỉ là manh mối.
  - Ở 3 ví dụ, kết quả của tool bảo agent ghi câu hỏi ra; cắt trước lệnh gọi thì một ví dụ hết hỏi.
  - Trên toàn bộ phiên, các lượt có gọi `wrap_up` hỏi **không nhiều hơn** (12,9% so với 17,7%). Nên không đề xuất chặn nó.
  - Subagent không bao giờ gọi nó (0 lần trong 1.158 file subagent).
- Chi tiết, ví dụ nguyên văn và nguồn: `11-finish-your-own-work.md`.

### Rủi ro còn lại
- Bớt hỏi làm tăng nguy cơ làm điều không được phép.
- Model nhỏ có thể chặn nhầm câu hỏi chính đáng (tốn một vòng) hoặc bỏ lọt câu hỏi thừa.
- Danh sách bằng chứng có thể bị điền cho có.

### Lời giải thích cho tùy chọn ownership (hiện cạnh công tắc)
- Câu này đổi cách model nhìn code, từ "sửa thêm vào chỗ có sẵn" sang "đây là code của mình, thiết kế do mình quyết".
- Theo Anthropic, model gộp code trùng nhiều hơn hẳn (từ dưới 10% lên khoảng 75% số lần chạy trên các việc nhỏ).
- Nó hay tự sửa thêm lỗi liên quan khi chưa được yêu cầu, và hay thêm test, tài liệu.
- Đôi khi nó đổi cách hoạt động của tính năng cũ; bản tóm tắt cuối có thể bỏ sót thay đổi nhỏ.
- Quy tắc "không refactor ngoài yêu cầu" không triệt tiêu hiệu ứng.
- Hợp: repo của chính người dùng, khi muốn agent cải thiện cấu trúc. Không hợp: repo của người khác, hoặc khi muốn thay đổi tối thiểu.

### Đã phản biện
- Cố vấn Opus 5.5 đã review. Các sửa chính:
  - Đưa kết quả thử của mình và rủi ro 5/12 vào.
  - Thay chỉ số đo từ khóa bằng gán nhãn tay.
  - Tách ownership ra khỏi giải pháp.
- Sau các comment của anh: bỏ việc báo Anthropic, thêm effort theo loại việc, viết lại lời giải thích ownership, hạ `wrap_up` xuống manh mối, đổi khung sang "kit cung cấp gì", nêu ràng buộc không có kinh phí thử.
- Sau câu "kk-reviewer vô nghĩa": thay bằng kiểm tra cuối lượt bằng model nhỏ (thứ 2), dùng cơ chế hook `prompt` có sẵn của Claude Code.
