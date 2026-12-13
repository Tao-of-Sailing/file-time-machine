use ftm_reader::Book;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut path = None;
    let mut round = None;
    let mut file = None;
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "ftm-reader --history 目录 [--round 编号] [--path 文件]");
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(invalid)?;
        match flag.to_str() {
            Some("--history") if path.is_none() => path = Some(PathBuf::from(value)),
            Some("--round") if round.is_none() => round = Some(value.into_string().map_err(|_| invalid())?),
            Some("--path") if file.is_none() => file = Some(value.into_string().map_err(|_| invalid())?),
            _ => return Err(invalid()),
        }
    }
    let mut book = Book::new(path.ok_or_else(invalid)?, round, file);
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let response = match serde_json::from_str::<Value>(&line?) {
            Ok(Value::Null) => break,
            Ok(request) => match book.handle(&request) {
                Ok(data) => json!({"data": data}),
                Err(error) => json!({"error": error.message()}),
            },
            Err(_) => json!({"error": "无法读取此记录"}),
        };
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
    Ok(())
}
