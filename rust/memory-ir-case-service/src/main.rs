//! Peer-authenticated source-bound synthetic episode repository service.

use std::path::Path;

/// Print the invocation contract and exit with the conventional usage status.
fn usage() -> ! {
    eprintln!("usage: case-memory-service PRIVATE_REPOSITORY");
    std::process::exit(2)
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let Some(root) = args.next() else { usage() };
    if args.next().is_some() {
        usage();
    }
    if let Err(error) =
        neural_stream_memory_ir_case_service::repository::ipc::serve(Path::new(&root))
    {
        eprintln!("case-memory-service: {error}");
        std::process::exit(1);
    }
}
