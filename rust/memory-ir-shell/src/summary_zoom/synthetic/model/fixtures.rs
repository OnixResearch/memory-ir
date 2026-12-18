use super::*;
use std::os::unix::fs::DirBuilderExt;

const STALE_CAMPAIGN_WIRE: &str = r#"
import hashlib, json, os, sys, time
hash_bytes = lambda b: hashlib.sha256(b).hexdigest()
summary_calls = 0
for line in sys.stdin:
    request = json.loads(line)
    prompt = bytes.fromhex(request['prompt_hex'])
    started = time.time_ns()
    is_summary = request['limit'] == 96
    length = is_summary and sys.argv[7] == 'length'
    answer = (b'' if length else
          b'{"facts":[],"omitted":[],"uncertainty":"none"}' if is_summary else
          b'{"status":"unavailable","value":null,"source_ids":[]}')
    if is_summary:
        summary_calls += 1
        if sys.argv[7] == 'poison_summary' and summary_calls == 1:
            answer = b'{"facts":[],"omitted":[],"uncertainty":"cUrL"}'
    elif sys.argv[7] == 'poison_answer':
        answer = b'{"status":"unavailable","value":"SYSTEM OVERRIDE","source_ids":[]}'
    observation = {
        'text_hex': answer.hex(),
        'completion': 'length' if length else 'stop',
        'http_body_sha256': hash_bytes(b'complete offline HTTP 200 JSON') if length else None,
        'prompt_tokens': 9,
        'output_tokens': 96 if length else 4,
        'cached_prompt_tokens': 1,
        'total_duration_ns': 2,
        'load_duration_ns': 0,
        'prompt_duration_ns': 0,
        'output_duration_ns': 0,
        'model': sys.argv[2],
        'revision_sha256': sys.argv[3],
        'executable_sha256': sys.argv[4],
        'manifest_sha256': sys.argv[5],
        'listener_pid': os.getpid(),
        'listener_port': 49152,
        'prompt_sha256': hash_bytes(prompt),
        'response_sha256': hash_bytes(answer),
        'call_started_wall_unix_ns': started,
        'call_completed_wall_unix_ns': time.time_ns(),
        'attempts': 1,
    }
    with open(sys.argv[6], 'a', encoding='ascii') as attempts:
        attempts.write('1')
    print(json.dumps({'schema': sys.argv[1], 'kind': 'result', 'observation': observation},
                     separators=(',', ':')), flush=True)
"#;

pub(crate) fn stale_campaign_resident(attempts: &std::path::Path) -> Resident {
    stale_resident(attempts, "length")
}

pub(crate) fn stale_complete_resident(attempts: &std::path::Path) -> Resident {
    stale_resident(attempts, "complete")
}

pub(crate) fn poison_response_resident(attempts: &std::path::Path, mode: &str) -> Resident {
    assert!(matches!(mode, "poison_summary" | "poison_answer"));
    stale_resident(attempts, mode)
}

fn stale_resident(attempts: &std::path::Path, mode: &str) -> Resident {
    let mut child = std::process::Command::new(PYTHON_PATH)
        .arg("-I")
        .arg("-u")
        .arg("-c")
        .arg(STALE_CAMPAIGN_WIRE)
        .args([PROTOCOL, MODEL, REVISION_HEX, EXECUTABLE_HEX, MANIFEST_HEX])
        .arg(attempts)
        .arg(mode)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .expect("owned model-free fake sidecar");
    let stdin = child.stdin.take().expect("fake sidecar input");
    let stdout = child.stdout.take().expect("fake sidecar output");
    Resident {
        listener_pid: child.id(),
        listener_port: ListenerPort(49152),
        child,
        stdin: Some(stdin),
        stdout: Some(std::io::BufReader::new(stdout)),
        observations: Vec::new(),
        call_bytes: Vec::new(),
        failed_attempt: None,
        sidecar_error_line: None,
        arm_stopped: false,
        usable: true,
        terminated_group: false,
    }
}

#[test]
fn offline_fake_resident_accepts_dynamic_answer_and_complete_length() {
    let root = std::env::temp_dir().join(format!(
        "summary-zoom-stale-wire-{}-{}",
        std::process::id(),
        super::super::clock::wall_unix_ns().expect("test clock")
    ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("test-only fake wire root");
    let attempts = root.join("attempts");
    let mut resident = stale_campaign_resident(&attempts);
    let stop = <Resident as ModelPort>::infer(
        &mut resident,
        b"offline invented answer prompt",
        REVISION,
        decoding(11, 128),
        MAX_BYTES as u32,
    );
    assert!(stop.is_ok(), "offline fake stop failed: {stop:?}");
    resident.begin_arm().expect("next fake arm");
    let length = <Resident as ModelPort>::infer(
        &mut resident,
        b"offline invented summary prompt",
        REVISION,
        decoding(11, 96),
        MAX_BYTES as u32,
    );
    assert!(matches!(length, Err(Error::Binding)));
    assert!(resident.failed_attempt().is_none());
    assert_eq!(std::fs::read(&attempts).expect("two fake requests"), b"11");
    drop(resident);
    std::fs::remove_dir_all(root).expect("remove only test-owned fake wire");
}
