use std::io;

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let missing = || io::Error::new(io::ErrorKind::InvalidInput, "ftm-mcp PLUGIN_ROOT PROJECT");
    let root = args.next().ok_or_else(missing)?;
    if root == "--self-check" {
        println!("ftm-mcp ok");
        return Ok(());
    }
    let project = match args.next() {
        Some(path) => path.into(),
        None => std::env::current_dir()?,
    };
    ftm_reader::mcp::serve(root.into(), project)
}
