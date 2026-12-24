# Ban-tin-Viet-AI-Agent

## Bản tin Việt 2.1 cho Windows x64

Bản tin Việt tìm bài công khai trên X trong 24 giờ qua, xếp hạng theo tương tác và soạn hai bản tiếng Việt. Bản đầy đủ dành cho Facebook Page, bản ngắn dành cho X. Bạn xem lại từng bản và nguồn trước khi quyết định đăng.

![Giao diện Bản tin Việt với sáu bài minh họa và nút Quét từ CSV](Giao-dien.png)

Mã ứng dụng và bộ kiểm thử viết bằng Rust. Bản này dùng trực tiếp giao diện Win32, WinHTTP, chuẩn hóa Unicode của Windows và winsqlite3. Không cần Python, Node.js, trình duyệt để hiển thị ứng dụng hay máy chủ web cục bộ.

### Chạy thử từ mã nguồn

Cài Rust stable với MSVC Build Tools và Windows SDK trên Windows x64. Chạy các lệnh sau trong PowerShell. Chế độ mẫu bỏ qua cả khóa API trong biến môi trường.

```powershell
git clone https://github.com/learn-rust-with-me/Ban-tin-Viet-AI-Agent.git
cd Ban-tin-Viet-AI-Agent
cargo run --locked --release -- --demo
```

Để dùng API, chạy `cargo run --locked --release`. Chương trình tìm cấu hình cạnh tệp EXE trong `target/release`. Nếu muốn chạy độc lập, chép `target/release/ban-tin-viet.exe` ra thư mục riêng và đổi tên thành `BanTinViet.exe`.

## Mở ứng dụng

1. Mở **BanTinViet.exe** từ thư mục có quyền ghi. Chương trình luôn bắt đầu với 6 bài hư cấu để tránh gọi API khi vừa mở. Chuyển giữa các nhóm và giữa hai bản dịch, thử sửa nội dung rồi sao chép kèm nguồn.
2. Chọn **Kết nối API**. Chọn **Yes** để mở **config.local.json** trong Notepad. Nếu tệp chưa tồn tại, chương trình tạo một mẫu trống cạnh tệp EXE. Lưu rồi khởi động lại ứng dụng. Các biến môi trường cùng tên được ưu tiên.
3. Bấm **Quét bài trên X**. Khi đã có dữ liệu thật, chọn một bài và dùng **Mở nguồn** để đối chiếu. Dữ liệu mẫu không thể đăng công khai.
4. Xác nhận quyền sử dụng bài đã chọn. Bấm **Dịch tiếng Việt** để tạo đồng thời bản dịch đầy đủ cho Fanpage và bản rút gọn cho X. Không có khóa OpenAI thì có thể nhập thủ công. Agent chỉ gửi văn bản bài đã chọn để dịch. Hãy kiểm tra tên riêng, số liệu, mốc thời gian và các điều kiện trong bản gốc.
5. Chọn kênh, sửa bản dịch, xem dòng nguồn tự động bên dưới. Bấm nút đăng để khóa bản nháp và kiểm tra tài khoản đích. Chọn **Quay lại sửa** hoặc **Xác nhận đăng**, sau đó xác nhận trong hộp thoại. Lặp lại nếu muốn đăng lên kênh còn lại. Mỗi kênh có lịch sử riêng.

Bản nháp chỉ được giữ trong bộ nhớ của phiên. Chương trình không tự chạy theo lịch. Lệnh **Sao chép cả nguồn** không ghi nhận một lượt đăng.

## Quét từ CSV với X Feed Digest

Chọn **Quét từ CSV** để nhập một trong hai định dạng của [X Feed Digest](https://github.com/ChineseLsh/x-feed-digest). Có thể thử đọc cả hai tệp mẫu ở chế độ `--demo` mà không cần kết nối mạng.

| Dữ liệu | Cột được đọc | Hành vi |
|---|---|---|
| [Danh sách tài khoản](examples/following.csv) | `Handle`, `username` hoặc `screen_name` | Tìm bài trong 24 giờ của các tài khoản đã chọn, tối đa 18 tài khoản mỗi truy vấn. |
| [Tệp bài viết](examples/digest.csv) | `tweet_id` | Lấy lại từ X theo nhóm tối đa 100 ID. Chỉ giữ bài còn hợp lệ trong 24 giờ. ID ví dụ chỉ dùng để thử định dạng. |

- Nếu tệp không có cột `Topic`, hãy chọn **AI & công nghệ**, **Quốc tế** hoặc **Kinh tế** trước khi bấm **Quét từ CSV**. Cột `Topic` tùy chọn dùng giá trị `tech`, `world` hoặc `biz`. Khi trùng tài khoản hoặc ID, dòng đầu tiên quyết định chủ đề.
- Với tệp xuất có cả `tweet_id` và `username`, Agent chỉ dùng ID để tra cứu. Nội dung, tác giả, thời điểm và đường dẫn gốc lấy từ X. Phần giới thiệu tài khoản và văn bản trong CSV không được gửi đến mô hình dịch.
- Dùng UTF-8, dấu phẩy hoặc tab, tối đa 4 MiB và 500 tài khoản hoặc ID riêng biệt. Agent hiển thị số kết quả tối đa trước khi quét. Chế độ CSV thay thế từ khóa trong lần quét đó. **Quét bài trên X** vẫn dùng từ khóa như trước.

## Nguồn tích hợp và giấy phép

- [X Feed Digest](https://github.com/ChineseLsh/x-feed-digest/tree/18fb8c6d0c76b84b8aa4a2fc3392811a0d61ad7a/backend/services) cung cấp quy ước nhập CSV và chia nhóm. [Mã Rust](src/agent/feed.rs) thực hiện trực tiếp trong ứng dụng. Xem [giấy phép MIT](third_party/x-feed-digest/LICENSE).
- [twitter-text](https://github.com/twitter/twitter-text/blob/30e2430d90cff3b46393ea54caf511441983c260/config/v3.json) cung cấp cấu hình v3 được nhúng khi biên dịch. [Bộ đếm Rust](src/x_text.rs) dùng chung quy tắc cho giao diện và lúc đăng. Đây là phép ước tính với một số chuỗi emoji và URL đặc biệt. Xem [giấy phép Apache 2.0](third_party/twitter-text/LICENSE).
- Dự án sử dụng [Apache 2.0](LICENSE). Phiên bản và ghi chú tích hợp nằm trong [THIRD_PARTY.txt](THIRD_PARTY.txt).

## Cấu hình

| Trường | Cách dùng |
|---|---|
| X_BEARER_TOKEN | Token đọc của ứng dụng X, dùng được để quét mà chưa cần cấu hình đăng. |
| X_USER_TOKEN | Token OAuth 2.0 của người dùng, có quyền tweet.read, tweet.write, users.read. Nếu thiếu X_BEARER_TOKEN, chương trình dùng token này để đọc. |
| X_USERNAME | Tài khoản đăng, ví dụ ten_tai_khoan. Được đối chiếu với /2/users/me. |
| FB_PAGE_ID và FB_PAGE_TOKEN | ID số và Page access token đúng Fanpage, có quyền tạo bài và các quyền phù hợp theo tài liệu Meta. |
| FB_GRAPH_VERSION | Mặc định v27.0. |
| OPENAI_API_KEY và OPENAI_MODEL | Khóa API và model hỗ trợ Responses API với JSON Schema. Mặc định gpt-6.3-astra. |
| PER_PAGE, PAGES, TOP | Số kết quả mỗi trang 10–100, số trang mỗi nhóm 1–5, số bài chọn mỗi nhóm 1–10. Mặc định lần lượt là 40, 1 và 3. |
| TECH_QUERY, WORLD_QUERY, BIZ_QUERY | Tùy chọn. Thay bộ từ khóa tiếng Anh có sẵn theo nhóm. Ví dụ đặt TECH_QUERY thành `(from:nguonA OR from:nguonB)` để chọn nguồn cụ thể. |

Phí API, token hết hạn và quyền thực tế do nhà cung cấp quyết định. Kiểm tra [quyền trên X](https://docs.x.com/fundamentals/authentication/guides/v2-authentication-mapping), [hướng dẫn Meta](https://developers.facebook.com/documentation/pages-api/posts) và [OpenAI](https://developers.openai.com/api/docs/quickstart). Không chia sẻ tệp cấu hình chứa khóa. Nếu chuyển từ phiên bản trước, đóng cả hai ứng dụng, sau đó có thể dùng lại config.local.json và history.sqlite3 bằng cách đặt bản sao bên cạnh EXE trong thư mục mới. Tránh ghi đè tệp có sẵn.

## Điều kiện chọn và đăng

- [X Recent Search](https://docs.x.com/x-api/posts/search-recent-posts) dùng mốc UTC chung từ 24 giờ trước đến 30 giây trước lúc quét. Giờ hiển thị là giờ địa phương. Chương trình loại bài tiếng Việt, bài trả lời, trích dẫn, đăng lại, nguồn bị hạn chế, bài gắn nhãn nhạy cảm và bài của X_USERNAME.
- Điểm = lượt thích + 3 × đăng lại + 2 × trích dẫn + trả lời. Loại trùng theo ID và văn bản sau khi bỏ các từ là URL. Mỗi nhóm chọn tối đa 3 bài trong cấu hình mặc định. Xếp hạng chỉ trong mẫu API trả về. Điểm tương tác không xác nhận tính đúng đắn của thông tin.
- Ứng dụng chỉ dịch văn bản của một bài, tối đa 30.000 ký tự đầu vào. Không tải ảnh, video, bài viết bên ngoài hay toàn bộ chuỗi. Không nhận kết quả dịch bị API báo chưa hoàn tất. [Bộ đếm X](https://docs.x.com/fundamentals/counting-characters) ước tính theo trọng số, tính cả nguồn và 23 ký tự cho URL. Emoji ghép và liên kết phức tạp có thể có sai lệch.
- Chỉ sử dụng nội dung có quyền xử lý và đăng lại. Ghi nguồn không cấp quyền dịch. Tham khảo [điều khoản X](https://docs.x.com/developer-terms/agreement) và [quy tắc tự động hóa](https://help.x.com/en/rules-and-policies/x-automation).
- Mỗi lần dịch hoặc đăng đều kiểm tra lại bài gốc. Việc đăng còn kiểm tra tài khoản đích. Lịch sử SQLite chỉ lưu ID, kênh, thời gian và trạng thái gửi. Nếu không rõ kết quả gửi, chương trình khóa đăng lại. Xác minh trên tài khoản thật trước khi xử lý. Nếu nguồn thay đổi sau khi đã đăng, hãy kiểm tra và chỉnh sửa hoặc gỡ bài trên từng kênh.

## Chạy từ PowerShell

Khởi động riêng chế độ mẫu để bỏ qua toàn bộ khóa.

```powershell
.\BanTinViet.exe --demo
```

Đối chiếu lượt gửi đang chờ. Thay 123 bằng ID bài nguồn, 456 bằng ID thật của bài đã gửi. Dùng x hoặc fb. Chỉ dùng unsent khi chắc chắn lần gửi chưa thành công. Quét lại để cập nhật trạng thái trên màn hình.

```powershell
.\BanTinViet.exe --resolve 123 x 456
.\BanTinViet.exe --resolve 123 fb unsent
```

## Mã nguồn và biên dịch

Dùng Rust stable với target x86_64-pc-windows-msvc, MSVC Build Tools và Windows SDK có winsqlite3.lib. Hai crate trực tiếp là windows-sys và serde_json. Cargo.lock cố định phiên bản. Các tệp JSON là cấu hình và dữ liệu mẫu, được nhúng lúc biên dịch.

```powershell
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
cargo tree --locked -e normal
```

Tệp kết quả là **target/release/ban-tin-viet.exe**. Chương trình đọc cấu hình từ thư mục chứa chính tệp thực thi. Các kiểm thử dùng API giả lập và SQLite tạm, không cần tài khoản.
