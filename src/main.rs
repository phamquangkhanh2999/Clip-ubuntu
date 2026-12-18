mod clipboard;
mod store;
mod ui;

use std::env;
use std::process::ExitCode;

fn print_usage() {
    println!(
        "\
Clip-RS — Clipboard Manager native GTK4 bằng Rust cho Ubuntu Wayland

Cách dùng:
  clip-rs                 Bật / Ẩn cửa sổ Clipboard Manager (chạy ngầm sẵn, mở tức thì <2ms)
  clip-rs --background    Khởi động ngầm ở chế độ ẩn (dùng cho autostart)
  clip-rs capture         Lưu 1 mục clipboard hiện tại
  clip-rs ingest <mime>   Nhận dữ liệu clipboard qua stdin (dùng cho cầu nối GNOME)
  clip-rs status          Xem số lượng mục đã lưu và trạng thái
  clip-rs --help          Hiển thị hướng dẫn"
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None => ui::run_gui(false),
        Some("--background") => ui::run_gui(true),
        Some("daemon") => clipboard::run_daemon(),
        Some("capture") => clipboard::capture_once(),
        Some("ingest") => {
            let mime = args
                .get(1)
                .map(String::as_str)
                .unwrap_or("text/plain;charset=utf-8");
            clipboard::ingest_from_stdin(mime)
        }
        Some("status") => {
            let s = store::HistoryStore::load();
            let pinned = s.items.iter().filter(|i| i.pinned).count();
            println!(
                "Clip-RS: {} mục ({} đã ghim) | Chế độ riêng tư: {}",
                s.items.len(),
                pinned,
                if s.paused { "BẬT" } else { "TẮT" }
            );
            Ok(())
        }
        Some("-h" | "--help" | "help") => {
            print_usage();
            Ok(())
        }
        Some(other) => Err(format!(
            "Tham số không hợp lệ: '{other}'. Chạy 'clip-rs --help' để xem hướng dẫn."
        )),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Lỗi: {err}");
            ExitCode::FAILURE
        }
    }
}
