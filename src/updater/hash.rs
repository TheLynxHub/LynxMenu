use std::fs::OpenOptions;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;

use windows::Win32::Security::Cryptography::{
    BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE, BCRYPT_MD5_ALGORITHM, BCRYPT_SHA1_ALGORITHM,
    BCRYPT_SHA256_ALGORITHM, BCRYPT_SHA512_ALGORITHM, BCryptCloseAlgorithmProvider,
    BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData,
    BCryptOpenAlgorithmProvider,
};
use windows::Win32::Storage::FileSystem::FILE_FLAG_SEQUENTIAL_SCAN;
use windows::core::PCWSTR;

use super::{HASH_MAX_CHUNK_BYTES, IO_CHUNK_BYTES};

/// Hash algorithms supported via Windows CNG (`BCrypt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashAlgorithm {
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

impl HashAlgorithm {
    pub fn label(self) -> &'static str {
        match self {
            Self::Md5 => "MD5",
            Self::Sha1 => "SHA-1",
            Self::Sha256 => "SHA-256",
            Self::Sha512 => "SHA-512",
        }
    }

    fn spec(self) -> (PCWSTR, usize) {
        match self {
            Self::Md5 => (BCRYPT_MD5_ALGORITHM, 16),
            Self::Sha1 => (BCRYPT_SHA1_ALGORITHM, 20),
            Self::Sha256 => (BCRYPT_SHA256_ALGORITHM, 32),
            Self::Sha512 => (BCRYPT_SHA512_ALGORITHM, 64),
        }
    }
}

/// Sizes the file hash read buffer between 64 KB and 1 MB based on file size.
pub(crate) fn hash_buffer_size(file_len: u64) -> usize {
    file_len.clamp(IO_CHUNK_BYTES as u64, HASH_MAX_CHUNK_BYTES as u64) as usize
}

/// Computes the lowercase hex digest of a file using Windows CNG (`BCrypt`) with sequential
/// read-ahead and a callback invoked with cumulative bytes read (return `false` to cancel).
pub fn hash_file_with_progress(
    path: &Path,
    algorithm: HashAlgorithm,
    on_progress: &mut dyn FnMut(u64) -> bool,
) -> Result<Option<String>, String> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_SEQUENTIAL_SCAN.0)
        .open(path)
        .map_err(|e| format!("Failed to open file for hash: {e}"))?;
    let buf_len = file
        .metadata()
        .map(|m| hash_buffer_size(m.len()))
        .unwrap_or(HASH_MAX_CHUNK_BYTES);
    hash_reader_inner(&mut file, algorithm, buf_len, on_progress)
}

/// Computes the lowercase hex digest of a file using Windows CNG (`BCrypt`).
pub fn hash_file(path: &Path, algorithm: HashAlgorithm) -> Result<String, String> {
    hash_file_with_progress(path, algorithm, &mut |_| true)?
        .ok_or_else(|| "Hash cancelled".to_string())
}

/// Computes the lowercase hex SHA-256 digest of a file using Windows CNG (`BCrypt`).
pub fn sha256_file(path: &Path) -> Result<String, String> {
    hash_file(path, HashAlgorithm::Sha256)
}

#[cfg(test)]
pub(super) fn sha256_reader(reader: &mut impl Read) -> Result<String, String> {
    hash_reader_inner(reader, HashAlgorithm::Sha256, IO_CHUNK_BYTES, &mut |_| true)?
        .ok_or_else(|| "Hash cancelled".to_string())
}

fn hash_reader_inner(
    reader: &mut impl Read,
    algorithm: HashAlgorithm,
    buf_len: usize,
    on_progress: &mut dyn FnMut(u64) -> bool,
) -> Result<Option<String>, String> {
    let (alg_id, digest_len) = algorithm.spec();
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        let status = BCryptOpenAlgorithmProvider(&mut alg, alg_id, None, Default::default());
        if status.is_err() {
            return Err(format!("BCryptOpenAlgorithmProvider failed: {status:?}"));
        }
        let mut hash = BCRYPT_HASH_HANDLE::default();
        let res = (|| -> Result<Option<String>, String> {
            let status = BCryptCreateHash(alg, &mut hash, None, None, 0);
            if status.is_err() {
                return Err(format!("BCryptCreateHash failed: {status:?}"));
            }
            let mut buf = vec![0u8; buf_len.max(IO_CHUNK_BYTES)];
            let mut total_read = 0u64;
            loop {
                if !on_progress(total_read) {
                    return Ok(None);
                }
                let n = reader
                    .read(&mut buf)
                    .map_err(|e| format!("Failed reading file for hash: {e}"))?;
                if n == 0 {
                    break;
                }
                total_read = total_read.saturating_add(n as u64);
                let status = BCryptHashData(hash, &buf[..n], 0);
                if status.is_err() {
                    return Err(format!("BCryptHashData failed: {status:?}"));
                }
            }
            let mut digest = [0u8; 64];
            let status = BCryptFinishHash(hash, &mut digest[..digest_len], 0);
            if status.is_err() {
                return Err(format!("BCryptFinishHash failed: {status:?}"));
            }
            let mut hex = String::with_capacity(digest_len * 2);
            for b in &digest[..digest_len] {
                use std::fmt::Write as _;
                let _ = write!(&mut hex, "{b:02x}");
            }
            Ok(Some(hex))
        })();
        if !hash.is_invalid() {
            let _ = BCryptDestroyHash(hash);
        }
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        res
    }
}

