use std::path::Path;
use rusqlite::Connection;

#[cfg(target_os = "windows")]
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};

/// Retrieve cookies for a given domain from Chrome and Edge profile databases on Windows.
/// No plaintext credentials are saved or exposed. Returns a formatted cookie header value (e.g. "name=val; name2=val2").
pub fn get_cookie_header(domain: &str) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let local_app_data = match std::env::var("LOCALAPPDATA") {
            Ok(val) => val,
            Err(_) => return Err("LOCALAPPDATA env var not found".to_string()),
        };

        let browsers = vec![
            ("Chrome", "Google/Chrome/User Data"),
            ("Edge", "Microsoft/Edge/User Data"),
        ];

        let mut all_cookies = Vec::new();

        for (name, rel_path) in browsers {
            let user_data_dir = std::path::PathBuf::from(&local_app_data).join(rel_path);
            let local_state_path = user_data_dir.join("Local State");

            if !local_state_path.exists() {
                continue;
            }

            // Get decrypted master key
            let master_key = match get_master_key(&local_state_path) {
                Ok(key) => key,
                Err(e) => {
                    tracing::warn!("Failed to get master key for {}: {}", name, e);
                    continue;
                }
            };

            // Locate potential profile directories
            let mut paths_to_try = Vec::new();
            paths_to_try.push(user_data_dir.join("Default").join("Network").join("Cookies"));

            if let Ok(entries) = std::fs::read_dir(&user_data_dir) {
                for entry in entries.flatten() {
                    if let Ok(file_type) = entry.file_type() {
                        if file_type.is_dir() {
                            let name_str = entry.file_name().to_string_lossy().into_owned();
                            if name_str.starts_with("Profile ") {
                                paths_to_try.push(entry.path().join("Network").join("Cookies"));
                            }
                        }
                    }
                }
            }

            for cookies_path in paths_to_try {
                if !cookies_path.exists() {
                    continue;
                }

                // Copy to temp directory to avoid database locking issues (Sharing Violation)
                let temp_cookies = std::env::temp_dir().join(format!("Cookies_Extract_{}_{}", name, uuid::Uuid::new_v4()));
                let copy_res = {
                    use std::fs::OpenOptions;
                    use std::os::windows::fs::OpenOptionsExt;

                    let mut src_opts = OpenOptions::new();
                    src_opts.read(true);
                    src_opts.share_mode(7); // FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE

                    src_opts.open(&cookies_path).and_then(|mut src_file| {
                        OpenOptions::new()
                            .write(true)
                            .create(true)
                            .truncate(true)
                            .open(&temp_cookies)
                            .and_then(|mut dst_file| {
                                std::io::copy(&mut src_file, &mut dst_file)
                            })
                    })
                };

                if let Err(e) = copy_res {
                    tracing::warn!("Failed to copy cookies DB for {}/{:?}: {}", name, cookies_path, e);
                    continue;
                }

                let conn = match Connection::open(&temp_cookies) {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = std::fs::remove_file(&temp_cookies);
                        tracing::warn!("Failed to open cookies DB for {}: {}", name, e);
                        continue;
                    }
                };

                let query_pattern = format!("%{}%", domain);
                let mut stmt = match conn.prepare(
                    "SELECT name, encrypted_value FROM cookies WHERE host_key LIKE ?1",
                ) {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = std::fs::remove_file(&temp_cookies);
                        tracing::warn!("Failed to prepare query: {}", e);
                        continue;
                    }
                };

                let mut rows = match stmt.query(rusqlite::params![query_pattern]) {
                    Ok(r) => r,
                    Err(e) => {
                        let _ = std::fs::remove_file(&temp_cookies);
                        tracing::warn!("Failed to query cookies: {}", e);
                        continue;
                    }
                };

                while let Ok(Some(row)) = rows.next() {
                    let cookie_name: String = row.get(0).unwrap_or_default();
                    let encrypted_val: Vec<u8> = row.get(1).unwrap_or_default();

                    if let Ok(decrypted) = decrypt_cookie(&encrypted_val, &master_key) {
                        if let Ok(val_str) = String::from_utf8(decrypted) {
                            let trimmed = val_str.trim().to_string();
                            if !trimmed.is_empty() {
                                all_cookies.push(format!("{}={}", cookie_name, trimmed));
                            }
                        }
                    }
                }

                let _ = std::fs::remove_file(&temp_cookies);
            }
        }

        if all_cookies.is_empty() {
            Ok(String::new())
        } else {
            Ok(all_cookies.join("; "))
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = domain;
        Ok(String::new())
    }
}

#[cfg(target_os = "windows")]
fn get_master_key(local_state_path: &Path) -> Result<Vec<u8>, String> {
    let content = std::fs::read_to_string(local_state_path).map_err(|e| e.to_string())?;
    let json_parsed: serde_json::Value = serde_json::from_str(&content).map_err(|e| e.to_string())?;

    let encrypted_key_b64 = json_parsed["os_crypt"]["encrypted_key"]
        .as_str()
        .ok_or_else(|| "Missing os_crypt.encrypted_key".to_string())?;

    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let encrypted_key = STANDARD.decode(encrypted_key_b64)
        .map_err(|e| e.to_string())?;

    if encrypted_key.len() < 5 {
        return Err("Encrypted key too short".to_string());
    }

    let clean_encrypted_data = &encrypted_key[5..];
    let decrypted_master_key = dpapi_decrypt(clean_encrypted_data)?;
    Ok(decrypted_master_key)
}

#[cfg(target_os = "windows")]
fn decrypt_cookie(encrypted_val: &[u8], master_key: &[u8]) -> Result<Vec<u8>, String> {
    if encrypted_val.len() < 15 {
        return Err("Encrypted value too short".to_string());
    }

    let prefix = &encrypted_val[0..3];
    if prefix != b"v10" && prefix != b"v11" {
        return Err("Invalid cookie prefix".to_string());
    }

    let iv = &encrypted_val[3..15];
    let ciphertext_and_tag = &encrypted_val[15..];

    let cipher = Aes256Gcm::new_from_slice(master_key)
        .map_err(|e| format!("AES GCM init failed: {e}"))?;
    let nonce = Nonce::from_slice(iv);
    let decrypted = cipher.decrypt(nonce, ciphertext_and_tag)
        .map_err(|e| format!("AES GCM decrypt failed: {e}"))?;

    Ok(decrypted)
}

#[cfg(target_os = "windows")]
fn dpapi_decrypt(data: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr;

    #[repr(C)]
    struct DATA_BLOB {
        cbData: u32,
        pbData: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptUnprotectData(
            pDataIn: *const DATA_BLOB,
            ppszDataDescr: *mut *mut u16,
            pOptionalEntropy: *const DATA_BLOB,
            pvReserved: *mut std::ffi::c_void,
            pPromptStruct: *mut std::ffi::c_void,
            dwFlags: u32,
            pDataOut: *mut DATA_BLOB,
        ) -> i32;
    }

    let mut input = DATA_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = DATA_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    unsafe {
        let success = CryptUnprotectData(
            &mut input,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            0,
            &mut output,
        );

        if success == 0 {
            return Err("CryptUnprotectData failed".to_string());
        }

        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let result = slice.to_vec();

        #[link(name = "kernel32")]
        extern "system" {
            fn LocalFree(hMem: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
        }
        LocalFree(output.pbData as *mut std::ffi::c_void);

        Ok(result)
    }
}
