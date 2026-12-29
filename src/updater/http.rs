use std::ffi::c_void;

use windows::Win32::Networking::WinHttp::{
    URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows::core::{PCWSTR, PWSTR};

use super::{APP_VERSION, IO_CHUNK_BYTES};

pub(super) fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

pub(super) fn winhttp_get(
    url: &str,
    max_bytes: usize,
    receive_timeout_ms: i32,
    github_api: bool,
    mut on_progress: impl FnMut(u64, Option<u64>),
    mut sink: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<u32, String> {
    if !url.starts_with("https://") {
        return Err("Only HTTPS URLs are allowed for updates.".to_string());
    }

    let url_w = wide_null(url);
    let mut host_buf = vec![0u16; 256];
    let mut path_buf = vec![0u16; 2048];
    let mut extra_buf = vec![0u16; 2048];
    let mut comps = URL_COMPONENTS {
        dwStructSize: size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        lpszExtraInfo: PWSTR(extra_buf.as_mut_ptr()),
        dwExtraInfoLength: extra_buf.len() as u32,
        ..Default::default()
    };

    unsafe {
        WinHttpCrackUrl(&url_w[..url_w.len() - 1], 0, &mut comps)
            .map_err(|e| format!("Invalid URL: {e}"))?;

        let host_len = comps.dwHostNameLength as usize;
        let host_w: Vec<u16> = host_buf[..host_len]
            .iter()
            .copied()
            .chain(std::iter::once(0))
            .collect();

        let path_len = comps.dwUrlPathLength as usize;
        let extra_len = comps.dwExtraInfoLength as usize;
        let mut target_w = Vec::with_capacity(path_len + extra_len + 1);
        target_w.extend_from_slice(&path_buf[..path_len]);
        target_w.extend_from_slice(&extra_buf[..extra_len]);
        if target_w.is_empty() {
            target_w.push(b'/' as u16);
        }
        target_w.push(0);

        let ua_w = wide_null(&format!("LynxMenu/{APP_VERSION}"));
        let session = WinHttpHandle(WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err("Failed to initialize Windows HTTP client.".to_string());
        }

        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, receive_timeout_ms);

        let connect = WinHttpHandle(WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), comps.nPort, 0));
        if connect.0.is_null() {
            return Err("Failed to connect to update server.".to_string());
        }

        let method_w = wide_null("GET");
        let accept_api_w = wide_null("application/vnd.github+json");
        let accept_bin_w = wide_null("*/*");
        let accept_ptr = if github_api {
            accept_api_w.as_ptr()
        } else {
            accept_bin_w.as_ptr()
        };
        let accept_arr = [PCWSTR(accept_ptr), PCWSTR::null()];

        let request = WinHttpHandle(WinHttpOpenRequest(
            connect.0,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            None,
            PCWSTR::null(),
            accept_arr.as_ptr(),
            WINHTTP_FLAG_SECURE,
        ));
        if request.0.is_null() {
            return Err("Failed to create HTTPS request.".to_string());
        }

        let headers = if github_api {
            Some(wide_null("X-GitHub-Api-Version: 2022-11-28\r\n"))
        } else {
            None
        };
        let headers_slice = headers.as_ref().map(|h| &h[..h.len() - 1]);
        WinHttpSendRequest(
            request.0,
            headers_slice,
            None,
            0,
            0,
            0,
        )
        .map_err(|e| format!("Network request failed: {e}"))?;

        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("No response from update server: {e}"))?;

        let mut status_code = 0u32;
        let mut status_size = size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status_code).cast()),
            &mut status_size,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("Failed reading HTTP status: {e}"))?;

        let mut content_len_val = 0u32;
        let mut cl_size = size_of::<u32>() as u32;
        let total = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut content_len_val).cast()),
            &mut cl_size,
            std::ptr::null_mut(),
        )
        .ok()
        .map(|()| u64::from(content_len_val));

        if status_code != 200 {
            return Ok(status_code);
        }

        let mut buf = vec![0u8; IO_CHUNK_BYTES];
        let mut downloaded = 0u64;
        loop {
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            )
            .map_err(|e| format!("Failed reading response stream: {e}"))?;
            if read == 0 {
                break;
            }
            let n = read as usize;
            downloaded += n as u64;
            if downloaded > max_bytes as u64 {
                return Err("Update response exceeded maximum allowed size.".to_string());
            }
            sink(&buf[..n])?;
            on_progress(downloaded, total);
        }

        Ok(status_code)
    }
}

