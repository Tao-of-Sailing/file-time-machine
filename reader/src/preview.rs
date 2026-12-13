use crate::store::{Error, Result};
use crate::text::png;
use serde_json::{json, Value};
#[cfg(unix)]
use std::ffi::{CStr, CString};
#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::process::{Command, ExitStatus, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
fn bounded(command: &mut Command, input: Option<&[u8]>, timeout: u64) -> Result<(ExitStatus, Vec<u8>)> {
    command.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn()?;
    let stdin = child.stdin.take();
    let mut stdout = child.stdout.take().unwrap();
    std::thread::scope(|scope| {
        let writer = scope.spawn(move || {
            if let (Some(mut pipe), Some(data)) = (stdin, input) {
                // A detector can finish once it has enough bytes.
                let _ = pipe.write_all(data);
            }
        });
        let reader = scope.spawn(move || {
            let mut data = Vec::new();
            stdout.read_to_end(&mut data).map(|_| data)
        });
        let end = Instant::now() + Duration::from_secs(timeout);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Error::Message("无法读取此记录"));
                }
            }
        };
        writer.join().map_err(|_| INVALID_IMAGE)?;
        Ok((status, reader.join().map_err(|_| INVALID_IMAGE)??))
    })
}

const INVALID_IMAGE: Error = Error::Message("无法解码图像，也无法可靠识别为文本。");

fn plain(bytes: &[u8]) -> Option<String> {
    let text = if bytes.starts_with(b"\xff\xfe\0\0") || bytes.starts_with(b"\0\0\xfe\xff") {
        let little = bytes[0] == 0xff;
        let data = &bytes[4..];
        if data.len() % 4 != 0 {
            return None;
        }
        data.chunks_exact(4).map(|c| {
            let c: [u8; 4] = c.try_into().unwrap();
            char::from_u32(if little { u32::from_le_bytes(c) } else { u32::from_be_bytes(c) })
        }).collect::<Option<String>>()?
    } else if bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff") {
        let little = bytes[0] == 0xff;
        let data = &bytes[2..];
        if data.len() % 2 != 0 {
            return None;
        }
        char::decode_utf16(data.chunks_exact(2).map(|c| {
            if little { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }
        })).collect::<std::result::Result<String, _>>().ok()?
    } else {
        std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).ok()?.to_owned()
    };
    (!text.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n' | '\x0c'))).then_some(text)
}

#[cfg(unix)]
struct Scratch(PathBuf);
#[cfg(unix)]
impl Scratch {
    fn new(source: &Path, store: &Path) -> Result<Self> {
        let source = source.canonicalize().unwrap_or_else(|_| source.to_path_buf());
        let store = store.canonicalize()?;
        let parent = [Some(Path::new("/private/tmp")), store.parent()].into_iter().flatten()
            .find(|p| !p.starts_with(&source) && !p.starts_with(&store))
            .ok_or(Error::Message("找不到工程和历史库以外的临时解码位置。"))?;
        let name = CString::new(parent.join("file-time-machine-preview-XXXXXX").as_os_str().as_bytes())
            .map_err(|_| INVALID_IMAGE)?;
        let mut name = name.into_bytes_with_nul();
        let path = unsafe { libc::mkdtemp(name.as_mut_ptr().cast()) };
        if path.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(Self(PathBuf::from(std::ffi::OsStr::from_bytes(unsafe { CStr::from_ptr(path) }.to_bytes()))))
    }
}
#[cfg(unix)]
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn render_raw(data: &[u8], source: &Path, store: &Path) -> Result<Value> {
    // Most documents need neither a subprocess nor a temporary file.
    if let Some(text) = plain(data) {
        let head = text.trim_start();
        let maybe_image = head.starts_with('<') || head.starts_with("/* XPM */")
            || head.starts_with("#define") || head.starts_with("%!")
            || matches!(head.as_bytes(), [b'P', b'1'..=b'7', b' ' | b'\n' | b'\r' | b'\t', ..]);
        if !maybe_image || head.starts_with("<!DOCTYPE html") || head.starts_with("<html") {
            return Ok(json!({"text":text}));
        }
    }
    let (_, output) = bounded(Command::new("/usr/bin/file").args(["-b", "--mime-type", "-"]),
        Some(&data[..data.len().min(65536)]), 3)?;
    let mime = String::from_utf8_lossy(&output);
    if !mime.starts_with("image/") {
        if let Some(text) = plain(data) {
            return Ok(json!({"text": text}));
        }
    }
    let scratch = Scratch::new(source, store)?;
    let suffix = match mime.trim() {
        "image/svg+xml" => ".svg",
        "image/x-xbitmap" => ".xbm",
        "image/x-portable-bitmap" => ".pbm",
        "image/x-portable-greymap" => ".pgm",
        "image/x-portable-pixmap" => ".ppm",
        _ => "",
    };
    let input = scratch.0.join(format!("content{suffix}"));
    let output = scratch.0.join("thumbnail.png");
    fs::write(&input, data)?;
    let (_, dimensions) = bounded(Command::new("/usr/bin/sips")
        .args(["-g", "pixelWidth", "-g", "pixelHeight"]).arg(&input), None, 5)?;
    let dimensions = String::from_utf8_lossy(&dimensions);
    let side = |key: &str| dimensions.lines().find_map(|line| {
        line.trim().strip_prefix(key)?.trim().parse::<u32>().ok().filter(|n| *n > 0)
    });
    let size = side("pixelWidth:").zip(side("pixelHeight:")).ok_or(INVALID_IMAGE)?;
    let mut convert = Command::new("/usr/bin/sips");
    if size.0.max(size.1) > 1800 {
        convert.args(["-Z", "1800"]);
    }
    let (status, _) = bounded(convert.args(["-s", "format", "png"]).arg(&input).arg("--out").arg(&output), None, 8)?;
    if !status.success() || !output.is_file() {
        return Err(Error::Message("本机无法解码此图像。"));
    }
    Ok(json!({"image": png(&fs::read(output)?)}))
}

#[cfg(windows)]
fn render_raw(data: &[u8], _: &Path, _: &Path) -> Result<Value> {
    use image::{ImageFormat, ImageReader, Limits};
    use std::io::Cursor;

    let mut decoder = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
    if decoder.format().is_none() {
        return plain(data).map(|text| json!({"text": text})).ok_or(INVALID_IMAGE);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    decoder.limits(limits);
    let decoded = decoder.decode().map_err(|_| INVALID_IMAGE)?;
    let thumbnail = if decoded.width().max(decoded.height()) > 1800 {
        decoded.thumbnail(1800, 1800)
    } else { decoded };
    let mut bytes = Cursor::new(Vec::new());
    thumbnail.write_to(&mut bytes, ImageFormat::Png).map_err(|_| INVALID_IMAGE)?;
    Ok(json!({"image": png(&bytes.into_inner())}))
}

// The caller has already verified source bytes. Cache only the derived preview,
// not permission, availability or a previous content check. No disk cache.
type Previews = std::collections::VecDeque<(String, Value, usize)>;
static CACHE: std::sync::Mutex<Previews> = std::sync::Mutex::new(Previews::new());
pub(crate) const CAPACITY: usize = 64 * 1024 * 1024;
pub(crate) fn cache_bytes(clear: bool) -> usize {
    let Ok(mut cache) = CACHE.lock() else { return 0 };
    let bytes = cache.iter().map(|e| e.2).sum();
    if clear {
        cache.clear()
    }
    bytes
}

pub fn render(data: &[u8], source: &Path, store: &Path) -> Result<Value> {
    let digest = crate::store::sha256(data);
    if let Ok(mut cache) = CACHE.lock() {
        if let Some(index) = cache.iter().position(|e| e.0 == digest) {
            let hit = cache.remove(index).unwrap();
            let value = hit.1.clone();
            cache.push_front(hit);
            return Ok(value);
        }
    }
    let value = render_raw(data, source, store)?;
    let cost = value["image"]
        .as_str()
        .or_else(|| value["text"].as_str())
        .map_or(0, str::len);
    if cost < CAPACITY / 2 {
        if let Ok(mut cache) = CACHE.lock() {
            while cache.len() >= 64 || cache.iter().map(|e| e.2).sum::<usize>() + cost > CAPACITY {
                cache.pop_back();
            }
            cache.push_front((digest, value.clone(), cost));
        }
    }
    Ok(value)
}
