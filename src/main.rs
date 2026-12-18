mod clipboard;
mod ocr;
mod store;
mod ui;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn print_usage() {
    println!(
        "\
Clip-RS — Clipboard Manager siêu mượt bằng Rust cho Ubuntu Wayland

Cách dùng:
  clip-rs             Mở / Đóng cửa sổ Clipboard Manager (single-instance toggle, phím tắt: Super+V)
  clip-rs daemon      Chạy dịch vụ nền theo dõi clipboard (0% CPU lúc nhàn rỗi)
  clip-rs capture     Lưu 1 mục clipboard hiện tại (được daemon tự gọi)
  clip-rs status      Xem số lượng mục đã lưu và trạng thái
  clip-rs --help      Hiển thị hướng dẫn"
    );
}

fn gui_pid_path() -> PathBuf {
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("clip-rs-gui.pid")
}

fn is_clip_rs_gui_pid(pid: u32) -> bool {
    let Ok(cmdline) = fs::read(format!("/proc/{pid}/cmdline")) else {
        return false;
    };
    let args: Vec<&str> = cmdline
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .filter_map(|s| std::str::from_utf8(s).ok())
        .collect();
    let Some(first) = args.first() else {
        return false;
    };
    first.ends_with("clip-rs") && args.len() == 1
}

/// Ensures only 1 GUI window ever exists: if already open, closes it and returns Ok(true).
fn toggle_existing_gui() -> bool {
    let pid_file = gui_pid_path();
    let Ok(raw) = fs::read_to_string(&pid_file) else {
        return false;
    };
    let Ok(pid) = raw.trim().parse::<u32>() else {
        let _ = fs::remove_file(&pid_file);
        return false;
    };
    if is_clip_rs_gui_pid(pid) {
        let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
        let _ = fs::remove_file(&pid_file);
        return true;
    }
    let _ = fs::remove_file(&pid_file);
    false
}

fn run_single_instance_gui() -> Result<(), String> {
    if toggle_existing_gui() {
        return Ok(());
    }
    let pid_file = gui_pid_path();
    let _ = fs::write(&pid_file, std::process::id().to_string());
    let res = ui::run_gui();
    let _ = fs::remove_file(&pid_file);
    res
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None => run_single_instance_gui(),
        Some("daemon") => clipboard::run_daemon(),
        Some("capture") => clipboard::capture_once(),
        Some("ingest") => {
            let mime = args.get(1).map(String::as_str).unwrap_or("text/plain;charset=utf-8");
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
