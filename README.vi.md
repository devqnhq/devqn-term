<div align="center">

<img src="app-icon.png" width="96" alt="">

# DevQN Term

**Một cửa sổ cho mọi server.**

SSH, SFTP, FTP, RDP và VNC trong một app miễn phí, mã nguồn mở, có hoàn tác cho file trên server.

[![Phiên bản](https://img.shields.io/github/v/release/devqnhq/devqn-term?color=0f766e&label=phi%C3%AAn%20b%E1%BA%A3n)](https://github.com/devqnhq/devqn-term/releases/latest) [![CI](https://github.com/devqnhq/devqn-term/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/devqnhq/devqn-term/actions/workflows/ci.yml) [![Giấy phép: MIT](https://img.shields.io/badge/gi%E1%BA%A5y%20ph%C3%A9p-MIT-0f766e)](LICENSE)

**[Tải bản cho Windows](https://github.com/devqnhq/devqn-term/releases/latest/download/DevQN-Term-setup.exe)** · [Trang giới thiệu](https://term.devqn.com/vi/) · [Báo lỗi](https://github.com/devqnhq/devqn-term/issues/new/choose) · [English](README.md)

<img src="docs/images/vi/ssh.png" alt="Một phiên SSH: khung file bên trái, terminal bên phải, tải của server ở dưới">

</div>

## Vì sao dùng DevQN Term

- **Hoàn tác cho server.** Đẩy nhầm, sửa nhầm hay xóa nhầm thì bấm một nút là trở lại như cũ, chạy cả qua FTP. Không cài gì lên server.
- **Mọi thứ ở một chỗ.** Terminal, file, màn hình từ xa và tunnel dùng chung một danh sách phiên, một cửa sổ.
- **Không giới hạn.** Không giới hạn số phiên, không có bản trả phí, không cần tài khoản.
- **Riêng tư.** Không thu thập dữ liệu. Mật khẩu nằm trong kho mật khẩu của hệ điều hành.

## Hình ảnh

<table>
  <tr>
    <td width="50%"><img src="docs/images/vi/undo.png" alt="Danh sách thay đổi trên server, mỗi mục có nút Hoàn tác"><br><b>Hoàn tác trên server</b>: trả lại cả lượt tải lên, hoặc chỉ vài file</td>
    <td width="50%"><img src="docs/images/vi/files.png" alt="Máy này bên trái, server bên phải, hàng đợi ở dưới"><br><b>Quản lý file</b>: hai khung, đứt mạng thì truyền tiếp</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/vi/split.png" alt="Bốn terminal của bốn server trong một cửa sổ"><br><b>Chia khung</b>: tối đa bốn phiên cạnh nhau</td>
    <td width="50%"><img src="docs/images/vi/compare.png" alt="Hai bản của một file, chỗ khác nhau được đánh dấu"><br><b>So sánh file</b>: thấy chỗ khác nhau và gộp lại</td>
  </tr>
</table>

## Cài đặt

| Hệ điều hành | Cách cài |
| --- | --- |
| Windows | **[Tải bộ cài](https://github.com/devqnhq/devqn-term/releases/latest/download/DevQN-Term-setup.exe)**, hoặc chọn trong [mọi phiên bản](https://github.com/devqnhq/devqn-term/releases) |
| macOS, Linux | Chưa có bộ cài, cần [tự build](README.md#build-from-source) |

> [!NOTE]
> Bộ cài chưa ký số nên Windows có thể cảnh báo. Chọn *More info*, rồi *Run anyway*.

## Tính năng

| Kết nối | Có gì |
| --- | --- |
| **SSH** | Mật khẩu, key (OpenSSH, PEM, PPK), SSH agent, đi qua máy trung gian, X11, tự kết nối lại |
| **SFTP, FTP, FTPS** | Quản lý file hai khung, hoàn tác, đồng bộ, chép thẳng giữa hai server |
| **RDP** | Copy/dán, tiếng, đổi cỡ, toàn màn hình. Trên Windows có thêm copy file, mọi phím tắt và bộ gõ tiếng Việt |
| **VNC** | Có sẵn trong app |
| **Khác** | Telnet, cổng serial, PowerShell, CMD, WSL |

- **Terminal:** khung file đi theo thư mục đang mở, thanh CPU/RAM/ổ đĩa/mạng, tunnel bấm một nút, gõ vào mọi tab SSH cùng lúc, chạy một lệnh trên nhiều server, lệnh mẫu có ô hỏi giá trị `{{tên}}`
- **File:** kéo thả, trên Windows kéo được cả ra Explorer, hàng đợi có tạm dừng và giới hạn tốc độ, đồng bộ có xem trước, sửa bằng trình có sẵn hoặc chương trình của bạn, lưu trên máy là lên server ngay
- **Phiên:** xếp theo thư mục, đánh dấu màu, ghi chú, `Ctrl+Shift+P` tìm mọi thứ và gõ không dấu cũng ra
- **Công cụ:** quét port, tra DNS, ping, traceroute, bật máy từ xa, tạo SSH key, chia sẻ một thư mục qua HTTP, FTP, TFTP
- **Giao diện:** sáng và tối, tiếng Việt và tiếng Anh

## Nhập phiên có sẵn

App tìm phiên của các chương trình khác trên máy, hoặc đọc file bạn chọn. App chỉ lấy tên, thư mục, host, port, user và đường dẫn key. **Không đọc mật khẩu đã lưu.**

<details>
<summary>Các chương trình và loại file nhập được</summary>

MobaXterm, PuTTY, KiTTY, WinSCP, mRemoteNG, RDCMan, FileZilla, Xshell, SecureCRT, Remmina, electerm, OpenSSH `~/.ssh/config`, `.rdp` và CSV.

</details>

## Bảo mật và riêng tư

- **Mật khẩu** chỉ lưu khi bạn chọn, nằm trong kho mật khẩu của hệ điều hành. Cũng có thể lấy từ file KeePass (`.kdbx`), app chỉ đọc file này. Có thể đặt thêm mật khẩu chủ để mã hóa.
- **Server** hiện key hoặc chứng chỉ ở lần kết nối đầu. Sau này nếu nó đổi, app cảnh báo.
- **Bản sao để hoàn tác** nằm trên máy bạn và được mã hóa.
- **Mạng:** app chỉ kết nối tới server bạn mở, và hỏi GitHub xem có bản mới không. Việc hỏi này tắt được trong Cài đặt.

> [!WARNING]
> Telnet, VNC và FTP không có TLS thì không mã hóa. Hãy dùng qua tunnel hoặc trong mạng tin cậy.

Thấy lỗi bảo mật thì báo riêng theo hướng dẫn ở [SECURITY.md](SECURITY.md).

## Đóng góp

Báo lỗi, góp ý, bản dịch và code đều được chào đón. Xem [cách build](README.md#build-from-source) và [CONTRIBUTING.md](CONTRIBUTING.md) (tiếng Anh).

## Giấy phép

[MIT](LICENSE).

<sub>DevQN Term là dự án độc lập. Tên các sản phẩm khác thuộc về chủ của chúng, chỉ nêu ở đây để cho biết nhập được file nào.</sub>
