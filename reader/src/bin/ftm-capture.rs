use ftm_reader::capture;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "ftm-capture --store 外置历史库 snapshot 工程目录 [--reuse 检查点] [--id 检查点] [--stats]";

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref().is_some_and(|arg| arg == "--help" || arg == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let usage = || USAGE.to_owned();
    if first.as_deref().is_none_or(|arg| arg != "--store") {
        return Err(usage());
    }
    let storage = PathBuf::from(args.next().ok_or_else(usage)?);
    if args.next().as_deref().is_none_or(|arg| arg != "snapshot") {
        return Err(usage());
    }
    let source = PathBuf::from(args.next().ok_or_else(usage)?);
    let mut reuse = None;
    let mut id = None;
    let mut show_stats = false;
    let as_id = |value: Option<OsString>| value.and_then(|arg| arg.into_string().ok()).ok_or_else(usage);
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--reuse") if reuse.is_none() => reuse = Some(as_id(args.next())?),
            Some("--id") if id.is_none() => id = Some(as_id(args.next())?),
            Some("--stats") if !show_stats => show_stats = true,
            _ => return Err(usage()),
        }
    }
    let (checkpoint, stats) = capture::snapshot(&source, &storage, reuse.as_deref(), id.as_deref())
        .map_err(|error| match &error {
            ftm_reader::Error::Io(err) => format!("无法访问工程或外置历史库（{err}）"),
            _ => error.message().to_owned(),
        })?;
    if show_stats {
        eprintln!("{}", serde_json::to_string(&stats).map_err(|error| error.to_string())?);
    }
    println!("{checkpoint}");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("失败：{error}");
            ExitCode::FAILURE
        }
    }
}
