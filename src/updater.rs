//! Manual-only GitHub Releases update helper.
//! IMPORTANT: `keyflip.exe` itself has ZERO network DLL imports (`ws2_32`, `winhttp`, `wininet`, etc.).
//! Update checks ONLY run when the user explicitly clicks "Check updates" and delegate HTTP
//! requests to a one-shot external `powershell.exe` child process.

use std::env;
use std::fs;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/88888x88888x88888-ops/keyflip/releases/latest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        download_url: String,
    },
    Downloading,
    Error,
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn parse_semver(tag: &str) -> Option<(u32, u32, u32)> {
    let clean = tag.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.');
    let maj = parts.next()?.parse::<u32>().ok()?;
    let min = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let pat = parts
        .next()
        .unwrap_or("0")
        .split(['-', '+'])
        .next()?
        .parse::<u32>()
        .ok()?;
    Some((maj, min, pat))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

fn extract_json_string_after(haystack: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = haystack.find(&needle)?;
    let rest = &haystack[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    if !after_colon.starts_with('"') {
        return None;
    }
    let inner = &after_colon[1..];
    let mut out = String::new();
    let mut escaped = false;
    for ch in inner.chars() {
        if escaped {
            out.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

fn extract_all_download_urls(json: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = json;
    let needle = "\"browser_download_url\"";
    while let Some(idx) = rest.find(needle) {
        let tail = &rest[idx..];
        if let Some(url) = extract_json_string_after(tail, "browser_download_url") {
            urls.push(url);
        }
        rest = &rest[idx + needle.len()..];
    }
    urls
}

/// Parses GitHub Releases JSON returning `(tag_name, download_url)`.
/// Prefers `keyflip-*-win64.zip` or `.exe` asset.
pub fn parse_latest_release_json(json: &str) -> Option<(String, String)> {
    let tag = extract_json_string_after(json, "tag_name")?;
    let urls = extract_all_download_urls(json);
    let preferred = urls
        .iter()
        .find(|u| {
            let l = u.to_ascii_lowercase();
            l.ends_with(".zip") && l.contains("win64")
        })
        .or_else(|| urls.iter().find(|u| u.to_ascii_lowercase().ends_with(".exe")))
        .or_else(|| urls.first())
        .cloned()?;
    Some((tag, preferred))
}

#[cfg(windows)]
pub fn check_latest_release_manual() -> UpdateState {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let ps_cmd = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         $r = Invoke-RestMethod -Uri '{LATEST_RELEASE_URL}' -Headers @{{'User-Agent'='KeyFlip-Updater';'Accept'='application/vnd.github+json'}} -TimeoutSec 12; \
         $r | ConvertTo-Json -Depth 5 -Compress"
    );

    let out = match Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        Ok(o) => o,
        Err(_) => return UpdateState::Error,
    };

    if !out.status.success() {
        return UpdateState::Error;
    }

    let body = String::from_utf8_lossy(&out.stdout);
    let Some((tag, url)) = parse_latest_release_json(&body) else {
        return UpdateState::Error;
    };

    if is_newer_version(current_version(), &tag) {
        UpdateState::Available {
            version: tag,
            download_url: url,
        }
    } else {
        UpdateState::UpToDate
    }
}

#[cfg(not(windows))]
pub fn check_latest_release_manual() -> UpdateState {
    UpdateState::Error
}

#[cfg(windows)]
pub fn download_and_spawn_replace_manual(download_url: &str) -> Result<(), String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let current_exe = env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = current_exe.to_string_lossy().to_string();
    let pid = std::process::id();
    let stage_dir = env::temp_dir().join(format!("keyflip_update_{pid}"));
    fs::create_dir_all(&stage_dir).map_err(|e| e.to_string())?;

    let is_zip = download_url.to_ascii_lowercase().ends_with(".zip");
    let dl_file = stage_dir.join(if is_zip { "release.zip" } else { "keyflip_new.exe" });
    let new_exe = stage_dir.join("keyflip_new.exe");

    let url_esc = download_url.replace('\'', "''");
    let dl_esc = dl_file.to_string_lossy().replace('\'', "''");
    let stage_esc = stage_dir.to_string_lossy().replace('\'', "''");
    let new_esc = new_exe.to_string_lossy().replace('\'', "''");

    let ps_cmd = if is_zip {
        format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             Invoke-WebRequest -Uri '{url_esc}' -OutFile '{dl_esc}' -Headers @{{'User-Agent'='KeyFlip-Updater'}} -TimeoutSec 30; \
             Expand-Archive -Path '{dl_esc}' -DestinationPath '{stage_esc}\\unzipped' -Force; \
             $found = Get-ChildItem -Path '{stage_esc}\\unzipped' -Filter 'keyflip.exe' -Recurse | Select-Object -First 1; \
             if (-not $found) {{ throw 'keyflip.exe missing in archive' }}; \
             Copy-Item -Path $found.FullName -Destination '{new_esc}' -Force"
        )
    } else {
        format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             Invoke-WebRequest -Uri '{url_esc}' -OutFile '{new_esc}' -Headers @{{'User-Agent'='KeyFlip-Updater'}} -TimeoutSec 30"
        )
    };

    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;

    if !out.status.success() || !new_exe.is_file() {
        return Err("Failed to download update package".to_string());
    }

    let bat_path = stage_dir.join("apply_update.cmd");
    let bat_body = format!(
        "@echo off\r\n\
         :wait\r\n\
         tasklist /FI \"PID eq {pid}\" 2>NUL | find /I \"{pid}\" >NUL\r\n\
         if not errorlevel 1 (\r\n\
           timeout /t 1 /nobreak >NUL\r\n\
           goto wait\r\n\
         )\r\n\
         copy /y \"{}\" \"{exe_str}\" >NUL\r\n\
         start \"\" \"{exe_str}\"\r\n\
         rmdir /s /q \"{}\" >NUL 2>&1\r\n",
        new_exe.display(),
        stage_dir.display()
    );
    fs::write(&bat_path, bat_body.as_bytes()).map_err(|e| e.to_string())?;

    Command::new("cmd.exe")
        .args(["/C", &bat_path.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[cfg(not(windows))]
pub fn download_and_spawn_replace_manual(_download_url: &str) -> Result<(), String> {
    Err("Windows only".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert_eq!(parse_semver("v0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_semver("1.2.3"), Some((1, 2, 3)));
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(!is_newer_version("0.1.0", "v0.1.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
    }

    #[test]
    fn parses_github_release_json() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "assets": [
                {"name": "checksums.txt", "browser_download_url": "https://example.com/checksums.txt"},
                {"name": "keyflip-v0.2.0-win64.zip", "browser_download_url": "https://example.com/keyflip-v0.2.0-win64.zip"}
            ]
        }"#;
        let (tag, url) = parse_latest_release_json(json).unwrap();
        assert_eq!(tag, "v0.2.0");
        assert_eq!(url, "https://example.com/keyflip-v0.2.0-win64.zip");
    }
}
