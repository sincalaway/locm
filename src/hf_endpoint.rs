//! Hugging Face 下载源（官方站点或镜像）。
//!
//! loCMD 默认访问 `https://huggingface.co`。在 Hugging Face 难以直连的网络中，用户可以在设置里
//! 改为 `https://hf-mirror.com` 或自己的 HTTPS 镜像。镜像只替换“请求起点”的主机：
//! 路径、仓库标识、文件名的校验以及 LFS SHA-256 校验都保持不变，所以镜像返回的内容
//! 仍必须与官方仓库元数据一致才会被保存。

use std::sync::RwLock;
use url::Url;

pub const OFFICIAL_ENDPOINT: &str = "https://huggingface.co";
pub const HF_MIRROR_ENDPOINT: &str = "https://hf-mirror.com";

static CURRENT: RwLock<Option<String>> = RwLock::new(None);

/// 规范化用户填写的下载源。空值表示官方站点。只接受不带凭据、查询、片段与路径的 HTTPS 根地址。
pub fn normalize(value: Option<&str>) -> Result<Option<String>, String> {
    let raw = match value.map(str::trim) {
        None | Some("") => return Ok(None),
        Some(raw) => raw.trim_end_matches('/'),
    };
    let parsed = Url::parse(raw).map_err(|_| "Hugging Face 下载源不是有效网址".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Hugging Face 下载源必须使用 HTTPS".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Hugging Face 下载源不能包含账号或密码".to_string());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("Hugging Face 下载源不能包含查询参数或片段".to_string());
    }
    if !(parsed.path().is_empty() || parsed.path() == "/") {
        return Err("Hugging Face 下载源只填写站点根地址，例如 https://hf-mirror.com".to_string());
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| "Hugging Face 下载源缺少主机名".to_string())?
        .to_ascii_lowercase();
    if host.parse::<std::net::IpAddr>().is_ok() || !host.contains('.') {
        return Err("Hugging Face 下载源必须是公开域名".to_string());
    }
    let normalized = match parsed.port() {
        Some(port) => format!("https://{host}:{port}"),
        None => format!("https://{host}"),
    };
    if normalized == OFFICIAL_ENDPOINT {
        return Ok(None);
    }
    Ok(Some(normalized))
}

/// 设置当前进程使用的下载源（已规范化）。
pub fn set(value: Option<String>) {
    if let Ok(mut current) = CURRENT.write() {
        *current = value;
    }
}

/// 当前下载源根地址，不带结尾斜杠。
pub fn base() -> String {
    CURRENT
        .read()
        .ok()
        .and_then(|value| value.clone())
        .unwrap_or_else(|| OFFICIAL_ENDPOINT.to_string())
}

/// 当前下载源的主机名（小写）。
pub fn mirror_host() -> Option<String> {
    CURRENT
        .read()
        .ok()
        .and_then(|value| value.clone())
        .and_then(|value| Url::parse(&value).ok())
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
}

/// Hugging Face 官方主机（含 Xet/CDN 使用的 hf.co 子域）。
pub fn is_official_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "huggingface.co"
        || host.ends_with(".huggingface.co")
        || host == "hf.co"
        || host.ends_with(".hf.co")
}

/// 下载与重定向允许的主机：官方主机，加上用户明确选择的镜像主机。
pub fn is_allowed_host(host: &str) -> bool {
    if is_official_host(host) {
        return true;
    }
    mirror_host().is_some_and(|mirror| mirror.eq_ignore_ascii_case(host))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_official_values_mean_default() {
        assert_eq!(normalize(None).unwrap(), None);
        assert_eq!(normalize(Some("  ")).unwrap(), None);
        assert_eq!(normalize(Some("https://huggingface.co/")).unwrap(), None);
    }

    #[test]
    fn mirror_is_normalized_to_a_bare_https_root() {
        assert_eq!(
            normalize(Some(" https://HF-Mirror.com/ "))
                .unwrap()
                .as_deref(),
            Some("https://hf-mirror.com")
        );
        assert_eq!(
            normalize(Some("https://mirror.example.org:8443"))
                .unwrap()
                .as_deref(),
            Some("https://mirror.example.org:8443")
        );
    }

    #[test]
    fn unsafe_mirror_values_are_rejected() {
        for value in [
            "http://hf-mirror.com",
            "https://user:pass@hf-mirror.com",
            "https://hf-mirror.com/models",
            "https://hf-mirror.com/?a=1",
            "https://127.0.0.1",
            "https://localhost",
            "ftp://hf-mirror.com",
            "hf-mirror.com",
        ] {
            assert!(
                normalize(Some(value)).is_err(),
                "{value} should be rejected"
            );
        }
    }

    #[test]
    fn official_hosts_are_suffix_bound() {
        assert!(is_official_host("huggingface.co"));
        assert!(is_official_host("cdn-lfs.huggingface.co"));
        assert!(is_official_host("us.aws.cdn.hf.co"));
        assert!(!is_official_host("huggingface.co.evil.example"));
        assert!(!is_official_host("evilhf.co"));
    }
}
