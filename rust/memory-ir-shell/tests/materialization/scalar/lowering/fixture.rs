pub const CODE: &str = "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-code";
pub const DATA: &str = "/nix/store/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb-data";
pub const RUNTIME: &str = "/nix/store/cccccccccccccccccccccccccccccccc-runtime";

pub fn sources()
-> neural_stream_memory_ir_shell::materialization::scalar::lowering::Sources<'static> {
    neural_stream_memory_ir_shell::materialization::scalar::lowering::Sources {
        code: CODE,
        data: DATA,
        runtime: RUNTIME,
        closure: &[RUNTIME],
    }
}

pub fn record() -> serde_json::Value {
    serde_json::json!({
        "addressing_mode": "content-addressed",
        "args": ["-c", format!("exec '{RUNTIME}/bin/steel' '{CODE}/ns_scalar_native.scm' < '{DATA}/training.json'")],
        "builder": "/bin/sh",
        "dynamic_plan_outputs": [],
        "env": {},
        "inputs": [CODE, DATA, RUNTIME],
        "name": "neural-scalar-materialization",
        "outputs": ["tensor", "transcript"],
        "sandbox": "native",
        "system": "x86_64-linux"
    })
}
