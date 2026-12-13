use crate::commands;
use serde_json::Value;
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "ftm --store 外置快照目录 <命令>\n\
  snapshot 工程目录 [--include 相对路径]... [--round-name 轮次]\n\
  list\n\
  changes A B\n\
  diff A B 相对路径\n\
  export A B --select 相对路径 [--select 相对路径]...";

fn execute(args: &[String]) -> Result<Value, String> {
    let [flag, store, command, tail @ ..] = args else { return Err(HELP.to_owned()) };
    if flag != "--store" { return Err(HELP.to_owned()); }
    let store = Path::new(store);
    let output = match (command.as_str(), tail) {
        ("snapshot", [source, flags @ ..]) => {
            let mut includes = Vec::new();
            let mut name = None;
            for pair in flags.chunks(2) {
                match pair {
                    [option, path] if option == "--include" => includes.push(path.clone()),
                    [option, value] if option == "--round-name" && name.is_none() => name = Some(value.as_str()),
                    _ => return Err(HELP.to_owned()),
                }
            }
            commands::snapshot(Path::new(source), store, (!includes.is_empty()).then_some(includes), name).map(Value::String)
        }
        ("list", []) | ("changes", [_, _]) | ("diff", [_, _, _]) => commands::read(store, command, tail),
        ("export", [before, after, flags @ ..]) if !flags.is_empty() => {
            let mut selected = vec![before.clone(), after.clone()];
            for pair in flags.chunks(2) {
                match pair {
                    [option, path] if option == "--select" => selected.push(path.clone()),
                    _ => return Err(HELP.to_owned()),
                }
            }
            commands::read(store, command, &selected)
        }
        _ => return Err(HELP.to_owned()),
    };
    output.map_err(|error| error.message().to_owned())
}

pub fn run(args: Vec<String>) -> ExitCode {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match execute(&args) {
        Ok(Value::String(output)) => println!("{output}"),
        Ok(output) => println!("{}", serde_json::to_string_pretty(&output).unwrap()),
        Err(error) => {
            eprintln!("失败：{error}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
