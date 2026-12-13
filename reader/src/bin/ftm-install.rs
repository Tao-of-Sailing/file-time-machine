#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match ftm_reader::win_install::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("文件时光机安装未完成：{}", error.message());
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("此安装入口用于 Windows x64。");
    std::process::exit(1);
}
