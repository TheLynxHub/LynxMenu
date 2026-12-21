//! Shared compressed self-extracting payload format for `LynxMenu-Setup.exe`.
//!
//! Layout:
//! `[lynxmenu-setup-stub.exe][xz_stream][compressed_len: u64 LE][b"LYNXSFX1"]`
//!
//! Inside `xz_stream` (BCJ x86 + LZMA2 + CRC64):
//! `[exe_len: u64 LE][lynx-menu.exe bytes][dll_len: u64 LE][lynxmenu_hook.dll bytes]`

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use lzma_rust2::{CheckType, FilterType, XzOptions, XzReader, XzWriter};

pub const SFX_MAGIC: &[u8; 8] = b"LYNXSFX1";
pub const SFX_FOOTER_LEN: usize = 16;

/// Extracted inner executable name; contains "setup" so `lynx-menu.exe` enters
/// installer mode automatically and `stop_running_lynxmenu` never kills it.
pub const EXTRACTED_EXE_NAME: &str = "LynxMenu-Setup-Payload.exe";
pub const EXTRACTED_DLL_NAME: &str = "lynxmenu_hook.dll";

/// Environment variable passed to the extracted installer so UAC elevation
/// relaunches the outer `LynxMenu-Setup.exe` instead of the temporary copy.
pub const LAUNCHER_ENV_VAR: &str = "LYNXMENU_SETUP_LAUNCHER";

const MAX_EXE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_DLL_BYTES: u64 = 32 * 1024 * 1024;

/// Byte range of the XZ-compressed overlay inside `LynxMenu-Setup.exe`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SfxTrailer {
    pub payload_offset: u64,
    pub payload_len: u64,
}

/// Parses and validates a 16-byte `LYNXSFX1` footer against the total file length.
pub fn parse_sfx_footer(file_len: u64, footer: &[u8; SFX_FOOTER_LEN]) -> Option<SfxTrailer> {
    if &footer[8..16] != SFX_MAGIC {
        return None;
    }
    let payload_len = u64::from_le_bytes(footer[0..8].try_into().ok()?);
    let total_trailer = payload_len.checked_add(SFX_FOOTER_LEN as u64)?;
    if payload_len == 0 || total_trailer >= file_len {
        return None;
    }
    Some(SfxTrailer {
        payload_offset: file_len - total_trailer,
        payload_len,
    })
}

/// Compresses `app_exe` and `hook_dll` into a single solid BCJ-x86 + LZMA2 XZ stream
/// and writes `[stub_exe][xz_stream][xz_len: u64 LE][b"LYNXSFX1"]` to `out_setup`.
pub fn pack_setup(
    stub_exe: &Path,
    app_exe: &Path,
    hook_dll: &Path,
    out_setup: &Path,
    preset: u32,
) -> io::Result<(u64, u64)> {
    let stub_bytes = std::fs::read(stub_exe)?;
    let app_len = std::fs::metadata(app_exe)?.len();
    let dll_len = std::fs::metadata(hook_dll)?.len();
    if app_len == 0 || dll_len == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "app executable and hook DLL must be non-empty",
        ));
    }

    let mut options = XzOptions::with_preset(preset);
    options.set_check_sum_type(CheckType::Crc64);
    options.prepend_pre_filter(FilterType::BcjX86, 0);

    let mut compressed = Vec::new();
    {
        let mut xz = XzWriter::new(&mut compressed, options)?;
        xz.write_all(&app_len.to_le_bytes())?;
        let mut app_file = BufReader::new(File::open(app_exe)?);
        let copied_app = io::copy(&mut app_file, &mut xz)?;
        if copied_app != app_len {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "app executable changed size during packing",
            ));
        }

        xz.write_all(&dll_len.to_le_bytes())?;
        let mut dll_file = BufReader::new(File::open(hook_dll)?);
        let copied_dll = io::copy(&mut dll_file, &mut xz)?;
        if copied_dll != dll_len {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "hook DLL changed size during packing",
            ));
        }

        xz.finish()?;
    }

    if let Some(parent) = out_setup.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut out = BufWriter::new(File::create(out_setup)?);
    out.write_all(&stub_bytes)?;
    out.write_all(&compressed)?;
    out.write_all(&(compressed.len() as u64).to_le_bytes())?;
    out.write_all(SFX_MAGIC)?;
    out.flush()?;

    let total_len =
        stub_bytes.len() as u64 + compressed.len() as u64 + SFX_FOOTER_LEN as u64;
    Ok((compressed.len() as u64, total_len))
}

/// Extracts the compressed `LYNXSFX1` payload from `setup_exe` into `dest_dir`,
/// returning the path to the extracted inner installer executable.
pub fn extract_setup_payload(setup_exe: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    let mut file =
        File::open(setup_exe).map_err(|e| format!("Failed to open installer file: {e}"))?;
    let file_len = file
        .metadata()
        .map_err(|e| format!("Failed to inspect installer file: {e}"))?
        .len();
    if file_len <= SFX_FOOTER_LEN as u64 {
        return Err("Installer payload is missing or truncated.".to_string());
    }

    file.seek(SeekFrom::End(-(SFX_FOOTER_LEN as i64)))
        .map_err(|e| format!("Failed to seek to installer footer: {e}"))?;
    let mut footer = [0u8; SFX_FOOTER_LEN];
    file.read_exact(&mut footer)
        .map_err(|e| format!("Failed to read installer footer: {e}"))?;
    let trailer = parse_sfx_footer(file_len, &footer)
        .ok_or_else(|| "Installer file is missing a valid compressed payload.".to_string())?;

    file.seek(SeekFrom::Start(trailer.payload_offset))
        .map_err(|e| format!("Failed to seek to compressed payload: {e}"))?;
    let limited = BufReader::new(file.take(trailer.payload_len));
    let mut xz = XzReader::new(limited, false);

    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to create temporary extraction folder: {e}"))?;

    let exe_len = read_u64_le(&mut xz, "executable length")?;
    if exe_len == 0 || exe_len > MAX_EXE_BYTES {
        return Err(format!("Invalid embedded executable size ({exe_len} bytes)."));
    }
    let exe_path = dest_dir.join(EXTRACTED_EXE_NAME);
    copy_exact(&mut xz, &exe_path, exe_len, "application executable")?;

    let dll_len = read_u64_le(&mut xz, "hook DLL length")?;
    if dll_len == 0 || dll_len > MAX_DLL_BYTES {
        return Err(format!("Invalid embedded hook DLL size ({dll_len} bytes)."));
    }
    let dll_path = dest_dir.join(EXTRACTED_DLL_NAME);
    copy_exact(&mut xz, &dll_path, dll_len, "Explorer hook DLL")?;

    // Drain to EOF so XzReader validates the stream CRC64 checksum and footer.
    let mut trailing = [0u8; 1];
    match xz.read(&mut trailing) {
        Ok(0) => Ok(exe_path),
        Ok(_) => Err("Compressed installer payload contains unexpected trailing data.".to_string()),
        Err(e) => Err(format!("Installer integrity check failed: {e}")),
    }
}

fn read_u64_le(reader: &mut impl Read, label: &str) -> Result<u64, String> {
    let mut buf = [0u8; 8];
    reader
        .read_exact(&mut buf)
        .map_err(|e| format!("Failed to decompress {label}: {e}"))?;
    Ok(u64::from_le_bytes(buf))
}

fn copy_exact(
    reader: &mut impl Read,
    dest: &Path,
    expected_len: u64,
    label: &str,
) -> Result<(), String> {
    let mut out = BufWriter::new(
        File::create(dest).map_err(|e| format!("Failed to create temporary {label}: {e}"))?,
    );
    let copied = io::copy(&mut reader.by_ref().take(expected_len), &mut out)
        .map_err(|e| format!("Failed to decompress {label}: {e}"))?;
    out.flush()
        .map_err(|e| format!("Failed to flush temporary {label}: {e}"))?;
    if copied != expected_len {
        return Err(format!(
            "Compressed {label} was truncated (expected {expected_len} bytes, got {copied})."
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_test_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("lynxmenu-setup-test-{tag}-{}-{nanos}", std::process::id()))
    }

    #[test]
    fn footer_validation_checks_magic_and_bounds() {
        let mut footer = [0u8; SFX_FOOTER_LEN];
        footer[0..8].copy_from_slice(&500u64.to_le_bytes());
        footer[8..16].copy_from_slice(SFX_MAGIC);

        let parsed = parse_sfx_footer(1516, &footer).expect("valid footer");
        assert_eq!(parsed.payload_offset, 1000);
        assert_eq!(parsed.payload_len, 500);

        // Wrong magic.
        footer[8..16].copy_from_slice(b"BADMAGIC");
        assert!(parse_sfx_footer(1516, &footer).is_none());

        // Zero payload length.
        footer[8..16].copy_from_slice(SFX_MAGIC);
        footer[0..8].copy_from_slice(&0u64.to_le_bytes());
        assert!(parse_sfx_footer(1516, &footer).is_none());

        // Payload exceeds file size.
        footer[0..8].copy_from_slice(&1500u64.to_le_bytes());
        assert!(parse_sfx_footer(1516, &footer).is_none());
    }

    #[test]
    fn pack_and_extract_roundtrip_verifies_contents_and_corruption() {
        let dir = unique_test_dir("roundtrip");
        std::fs::create_dir_all(&dir).unwrap();

        let stub = dir.join("stub.exe");
        let app = dir.join("lynx-menu.exe");
        let dll = dir.join("lynxmenu_hook.dll");
        let out = dir.join("LynxMenu-Setup.exe");
        let extract_dir = dir.join("extracted");

        let stub_data = b"MZstub-placeholder-header";
        let app_data: Vec<u8> = (0..65536).map(|i| ((i * 31) & 0xFF) as u8).collect();
        let dll_data: Vec<u8> = (0..4096).map(|i| ((i * 17 + 3) & 0xFF) as u8).collect();

        std::fs::write(&stub, stub_data).unwrap();
        std::fs::write(&app, &app_data).unwrap();
        std::fs::write(&dll, &dll_data).unwrap();

        let (compressed_len, total_len) = pack_setup(&stub, &app, &dll, &out, 1).unwrap();
        assert!(compressed_len > 0);
        assert_eq!(
            total_len,
            stub_data.len() as u64 + compressed_len + SFX_FOOTER_LEN as u64
        );

        let extracted_exe = extract_setup_payload(&out, &extract_dir).unwrap();
        assert_eq!(std::fs::read(&extracted_exe).unwrap(), app_data);
        assert_eq!(
            std::fs::read(extract_dir.join(EXTRACTED_DLL_NAME)).unwrap(),
            dll_data
        );

        // Flip a byte inside the compressed stream and verify CRC64 catches it.
        let mut corrupted = std::fs::read(&out).unwrap();
        let mid = stub_data.len() + (compressed_len as usize / 2);
        corrupted[mid] ^= 0xFF;
        let bad_out = dir.join("LynxMenu-Setup-Bad.exe");
        std::fs::write(&bad_out, corrupted).unwrap();
        let bad_extract = dir.join("extracted_bad");
        assert!(extract_setup_payload(&bad_out, &bad_extract).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
