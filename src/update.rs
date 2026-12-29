use anyhow::{Context, Result, ensure};
use semver::Version;
use serde_json::Value;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Networking::WinHttp::*;

const HOME: &str = "https://github.com/Evelynn226/GlassClip";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn open(releases: bool) -> Result<()> {
    let mut url = HOME.to_string();
    if releases {
        url.push_str("/releases/latest");
    }
    let wide: Vec<_> = url.encode_utf16().chain([0]).collect();
    let status = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            null_mut(),
            null(),
            wide.as_ptr(),
            null(),
            null(),
            1,
        )
    };
    ensure!(status as isize > 32, "无法打开浏览器，请访问 {url}");
    Ok(())
}

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Self> {
        if p.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(Self(p))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn checked(ok: i32) -> Result<()> {
    if ok == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
#[derive(Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Missing,
    Current,
    Available(String),
    Failed(String),
}
impl Status {
    pub fn label(&self) -> String {
        match self {
            Self::Idle => "尚未检查".into(),
            Self::Checking => "正在检查…".into(),
            Self::Missing => "未找到公开正式版".into(),
            Self::Current => "未发现更新".into(),
            Self::Available(v) => format!("新版 {v} · 查看发布页 ↗"),
            Self::Failed(e) => format!("检查失败 · {e}"),
        }
    }
}
fn compare(tag: &str) -> Result<Status> {
    let v =
        Version::parse(tag.strip_prefix(['v', 'V']).unwrap_or(tag)).context("无法识别版本号")?;
    ensure!(v.pre.is_empty(), "未找到正式版");
    Ok(if v.cmp_precedence(&Version::parse(VERSION)?).is_gt() {
        Status::Available(v.to_string())
    } else {
        Status::Current
    })
}
fn parse(status: u32, body: &[u8]) -> Result<Status> {
    if status == 404 {
        return Ok(Status::Missing);
    }
    ensure!(status == 200, "GitHub HTTP {status}");
    let data: Value = serde_json::from_slice(body)?;
    ensure!(
        data["draft"] == false && data["prerelease"] == false,
        "未找到正式版"
    );
    compare(data["tag_name"].as_str().context("缺少版本号")?)
}
fn redirect(location: &str) -> Result<Status> {
    let prefix = format!("{HOME}/releases/tag/");
    let name = location
        .strip_prefix(&prefix)
        .context("未找到 GlassClip 稳定版标签")?;
    compare(name)
}

// Only request public release metadata, never clipboard contents or settings.
pub fn check() -> Result<Status> {
    // HEAD on the public latest-release link avoids consuming the GitHub
    // API quota. Some proxies strip Location, so also support the JSON API.
    request(true).or_else(|_| request(false))
}
fn request(page: bool) -> Result<Status> {
    use windows_sys::w;
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("GlassClip"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        checked(WinHttpSetTimeouts(session.0, 4000, 5000, 5000, 8000))?;
        let (domain, verb, path) = if page {
            (
                w!("github.com"),
                w!("HEAD"),
                w!("/Evelynn226/GlassClip/releases/latest"),
            )
        } else {
            (
                w!("api.github.com"),
                w!("GET"),
                w!("/repos/Evelynn226/GlassClip/releases/latest"),
            )
        };
        let host = Handle::new(WinHttpConnect(session.0, domain, 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(
            host.0,
            verb,
            path,
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let flags = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
        checked(WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&flags as *const u32).cast(),
            4,
        ))?;
        checked(WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0))?;
        checked(WinHttpReceiveResponse(req.0, null_mut()))?;
        let mut status = 0u32;
        let mut len = 4;
        checked(WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_FLAG_NUMBER | WINHTTP_QUERY_STATUS_CODE,
            null(),
            (&mut status as *mut u32).cast(),
            &mut len,
            null_mut(),
        ))?;
        if page {
            ensure!((300..400).contains(&status), "GitHub 返回 HTTP {status}");
            let mut location = [0u16; 1024];
            let mut size = std::mem::size_of_val(&location) as u32;
            checked(WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                location.as_mut_ptr().cast(),
                &mut size,
                null_mut(),
            ))?;
            return redirect(&String::from_utf16(&location[..size as usize / 2])?);
        }
        let mut bytes = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let mut n = 0;
            checked(WinHttpReadData(
                req.0,
                buf.as_mut_ptr().cast(),
                buf.len() as _,
                &mut n,
            ))?;
            if n == 0 {
                break;
            }
            ensure!(bytes.len() + n as usize <= 2_000_000, "响应过长");
            bytes.extend_from_slice(&buf[..n as usize]);
        }
        parse(status, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_releases_only() -> Result<()> {
        assert_eq!(
            redirect(&format!("{HOME}/releases/tag/v9.10.1"))?,
            Status::Available("9.10.1".into())
        );
        assert_eq!(compare(VERSION)?, Status::Current);
        assert_eq!(compare("1.3.1")?, Status::Current);
        assert_eq!(parse(404, b"")?, Status::Missing);
        assert!(parse(403, b"").is_err());
        assert!(redirect("https://example.com/releases/tag/v9.0.0").is_err());
        for tag in ["v9.0.0-alpha", "2.x", "v2.0.1/path"] {
            assert!(compare(tag).is_err())
        }
        for (draft, pre) in [(true, false), (false, true), (false, false)] {
            let body = serde_json::json!({"tag_name":"v8.0.0","draft":draft,"prerelease":pre});
            assert_eq!(
                parse(200, body.to_string().as_bytes()).is_ok(),
                !(draft || pre)
            );
        }
        Ok(())
    }
    #[test]
    #[ignore = "Uses the official public GitHub releases endpoint"]
    fn live_check() -> Result<()> {
        eprintln!("{:?}", check()?);
        Ok(())
    }
}
