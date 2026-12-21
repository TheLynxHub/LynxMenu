//! Build-time CLI that compresses `lynx-menu.exe` and `lynxmenu_hook.dll` into
//! a standalone self-extracting `LynxMenu-Setup.exe`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use lynxmenu_setup::pack_setup;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 || args.len() > 5 {
        eprintln!(
            "Usage: lynxmenu-setup-pack <stub_exe> <app_exe> <hook_dll> <out_setup_exe> [preset=7]"
        );
        return ExitCode::from(2);
    }

    let stub_exe = PathBuf::from(&args[0]);
    let app_exe = PathBuf::from(&args[1]);
    let hook_dll = PathBuf::from(&args[2]);
    let out_setup = PathBuf::from(&args[3]);
    let preset: u32 = args
        .get(4)
        .and_then(|s| s.parse().ok())
        .unwrap_or(7)
        .clamp(0, 9);

    let raw_bytes = std::fs::metadata(&app_exe)
        .map(|m| m.len())
        .unwrap_or(0)
        + std::fs::metadata(&hook_dll)
            .map(|m| m.len())
            .unwrap_or(0);

    let start = Instant::now();
    match pack_setup(&stub_exe, &app_exe, &hook_dll, &out_setup, preset) {
        Ok((compressed_len, total_len)) => {
            let ratio = if raw_bytes > 0 {
                (compressed_len as f64 / raw_bytes as f64) * 100.0
            } else {
                0.0
            };
            println!(
                "Packed {} in {:.1}s: {:.2} MB raw -> {:.2} MB XZ ({:.1}%), {:.2} MB total",
                out_setup.display(),
                start.elapsed().as_secs_f64(),
                raw_bytes as f64 / (1024.0 * 1024.0),
                compressed_len as f64 / (1024.0 * 1024.0),
                ratio,
                total_len as f64 / (1024.0 * 1024.0),
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Failed to pack setup executable: {err}");
            ExitCode::from(1)
        }
    }
}
