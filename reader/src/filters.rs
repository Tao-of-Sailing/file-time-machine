use crate::{casefold::fold, store::basename};
use regex::{bytes::Regex as BytesRegex, Regex};
use std::sync::LazyLock;

static SECRET_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!(
    r"(?:^|[._ -])(?:credentials?|secrets?|tokens?|passwords?|passwd|api[-_]?key|private[-_]?key|",
    r"service[-_]?account|id_(?:rsa|ecdsa|ed25519|dsa))(?:[._ -]|$)|",
    r"\.(?:key|pem|crt|cer|der|p12|pfx|ppk|jks|keystore|mobileprovision|kdbx)$|",
    r"^(?:auth\.json|kubeconfig|netrc|env)$|私钥|密钥|账号凭据|密码|证书"
)).unwrap());


pub fn excluded(name: &str, directory: bool) -> Option<&'static str> {
    let name = fold(name);
    if name.starts_with('.') || matches!(name.as_str(), "讨论资料" | "agent-memory" | "agent记忆") {
        return Some("隐藏或私有内容");
    }
    if SECRET_NAME.is_match(&name) {
        return Some("可能含凭据、密钥或证书");
    }
    let dependency = matches!(name.as_str(), "node_modules" | "vendor" | "venv" | "site-packages"
        | "__pycache__" | "build" | "dist" | "target" | "cache" | "caches" | "coverage"
        | "deriveddata" | "pods");
    if directory && dependency || [".pyc", ".pyo", ".o", ".class"].iter().any(|end| name.ends_with(end)) {
        return Some("依赖、缓存或构建产物");
    }
    None
}

pub fn conditional(path: &str) -> bool {
    excluded(basename(path), false).is_none()
}

static PEM_HEADER: LazyLock<BytesRegex> = LazyLock::new(|| {
    BytesRegex::new(r"-----BEGIN (?:[A-Z0-9 ]*PRIVATE KEY|CERTIFICATE)-----").unwrap()
});
static CREDENTIAL: LazyLock<BytesRegex> = LazyLock::new(|| {
    BytesRegex::new(concat!(
        r#"(?i-u)(?:authorization|password|passwd|api[-_]?key|access[-_]?token|"#,
        r#"refresh[-_]?token|client[-_]?secret|secret[-_]?key)["']?[ \t]*[:=][ \t]*["']?[^ \t\r\n"'#;,}]"#
    )).unwrap()
});

pub fn sensitive(data: &[u8]) -> Option<&'static str> {
    if PEM_HEADER.is_match(data) {
        return Some("含私钥或证书");
    }
    if (data.contains(&b':') || data.contains(&b'=')) && CREDENTIAL.is_match(data) {
        return Some("疑似含凭据");
    }
    None
}
