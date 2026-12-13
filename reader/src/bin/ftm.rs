fn main() -> std::process::ExitCode {
    ftm_reader::cli::run(std::env::args().skip(1).collect())
}
