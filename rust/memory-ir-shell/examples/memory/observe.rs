//! Read this process's kernel memory limits. Does not dispatch a native build.
#[derive(clap::Parser)]
struct Arguments {}

#[cfg(target_os = "linux")]
fn main() -> Result<(), String> {
    let _arguments = <Arguments as clap::Parser>::parse();
    let observation =
        neural_stream_memory_ir_shell::materialization::build::memory::observe_current()
            .map_err(|error| format!("kernel observation rejected: {error:?}"))?;
    println!("{observation:?}");
    println!("execution_authenticated=false promotion=false");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), String> {
    Err("kernel observation requires Linux cgroup v2".to_owned())
}
