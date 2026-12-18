//! `memory-ir-fixture` reads each input path argument as one regular file,
//! opened without blocking and read within its bound.

/// Inclusive bound on the suite path, as in the binary.
const SUITE_LIMIT: usize = 256 * 1024;
/// Inclusive bound on each policy path, as in the binary.
const POLICY_LIMIT: usize = 64 * 1024;

type TestResult = Result<(), Box<dyn std::error::Error>>;
/// Exit code, stdout and stderr of one run.
type Outcome = (Option<i32>, Vec<u8>, String);

fn upstream(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(label: &str) -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!(
            "memory-ir-fixture-inputs-{}-{label}",
            std::process::id()
        ));
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn fifo(&self, name: &str) -> std::io::Result<std::path::PathBuf> {
        let path = self.0.join(name);
        rustix::fs::mknodat(
            rustix::fs::CWD,
            &path,
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
            0,
        )?;
        Ok(path)
    }

    // A copy of `source` with trailing spaces up to exactly `length` bytes; JSON
    // ignores them.
    fn padded(
        &self,
        name: &str,
        source: &[u8],
        length: usize,
    ) -> std::io::Result<std::path::PathBuf> {
        let path = self.0.join(name);
        let mut bytes = source.to_vec();
        bytes.resize(length, b' ');
        std::fs::write(&path, bytes)?;
        Ok(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Run `memory-ir-fixture` once; a run still going after the deadline is
/// killed and reported as blocked.
fn run(
    scratch: &Scratch,
    args: &[&std::path::Path],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let stdout_path = scratch.0.join("stdout");
    let stderr_path = scratch.0.join("stderr");
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_memory-ir-fixture"))
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::fs::File::create(&stdout_path)?)
        .stderr(std::fs::File::create(&stderr_path)?)
        .spawn()?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if std::time::Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err(format!("memory-ir-fixture {args:?} blocked").into());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    Ok((
        status.code(),
        std::fs::read(stdout_path)?,
        std::fs::read_to_string(stderr_path)?,
    ))
}

fn refusal(message: &str) -> Outcome {
    (
        Some(2),
        Vec::new(),
        format!("MEMORY_IR_FIXTURE_ERROR {message}\n"),
    )
}

// A FIFO, a device or a directory is refused without waiting for a writer or
// reading without end; a regular file is accepted up to the bound inclusive.
#[test]
fn suite_path_is_one_bounded_regular_file() -> TestResult {
    let scratch = Scratch::new("suite")?;
    let suite = upstream("research/current/memory_ir_typed_core/fixtures/invalidation_v2.json");
    let suite_arg = std::path::Path::new("suite");
    let (code, expected, stderr) = run(&scratch, &[suite_arg, &suite])?;
    assert_eq!((code, stderr.as_str()), (Some(0), ""));

    let fifo = scratch.fifo("fifo")?;
    let not_regular = refusal("suite is not a regular file");
    for path in [
        fifo.as_path(),
        std::path::Path::new("/dev/zero"),
        &scratch.0,
    ] {
        assert_eq!(run(&scratch, &[suite_arg, path])?, not_regular, "{path:?}");
    }

    let bytes = std::fs::read(&suite)?;
    let over = scratch.padded("over.json", &bytes, SUITE_LIMIT + 1)?;
    assert_eq!(
        run(&scratch, &[suite_arg, &over])?,
        refusal("suite exceeds 262144 bytes")
    );
    let at_limit = scratch.padded("at-limit.json", &bytes, SUITE_LIMIT)?;
    assert_eq!(
        run(&scratch, &[suite_arg, &at_limit])?,
        (Some(0), expected, String::new())
    );
    Ok(())
}

// Each policy path is checked on its own: a FIFO or device in either place is
// refused, as is a file over the bound; a manifest at the bound still loads.
#[test]
fn policy_paths_are_bounded_regular_files() -> TestResult {
    let scratch = Scratch::new("policy")?;
    let manifest = upstream("config/generated/memory-policy.manifest.json");
    let policy = upstream("config/generated/memory-policy.json");
    let policy_arg = std::path::Path::new("policy");
    let (code, expected, stderr) = run(&scratch, &[policy_arg, &manifest, &policy])?;
    assert_eq!((code, stderr.as_str()), (Some(0), ""));

    let fifo = scratch.fifo("fifo")?;
    let zero = std::path::Path::new("/dev/zero");
    for device in [fifo.as_path(), zero] {
        assert_eq!(
            run(&scratch, &[policy_arg, device, &policy])?,
            refusal("policy manifest is not a regular file"),
            "{device:?}"
        );
        assert_eq!(
            run(&scratch, &[policy_arg, &manifest, device])?,
            refusal("policy is not a regular file"),
            "{device:?}"
        );
    }

    let manifest_bytes = std::fs::read(&manifest)?;
    let over = scratch.padded("manifest-over.json", &manifest_bytes, POLICY_LIMIT + 1)?;
    assert_eq!(
        run(&scratch, &[policy_arg, &over, &policy])?,
        refusal("policy manifest exceeds 65536 bytes")
    );
    let over = scratch.padded(
        "policy-over.json",
        &std::fs::read(&policy)?,
        POLICY_LIMIT + 1,
    )?;
    assert_eq!(
        run(&scratch, &[policy_arg, &manifest, &over])?,
        refusal("policy exceeds 65536 bytes")
    );
    let at_limit = scratch.padded("manifest-at-limit.json", &manifest_bytes, POLICY_LIMIT)?;
    assert_eq!(
        run(&scratch, &[policy_arg, &at_limit, &policy])?,
        (Some(0), expected, String::new())
    );
    Ok(())
}

/// The synthetic tensor product the materialization tests write.
const TENSOR: &str =
    "NEURAL_SCALAR_TENSOR_V1\nbinary64-decimal\nshape=2\nweight,bias\n0.125\n-0.0625\n";

/// Sixteen frozen rows per partition, or the eight-family training rows, in
/// the producer's order: negative then positive, steps one to four.
fn pilot_rows(label: &str, families: &[u8], answer_only: bool) -> String {
    let mut text = String::new();
    for &family in families {
        for is_negative in [true, false] {
            for step in 1..=4_u64 {
                let label_value = if is_negative { "0.0" } else { "1.0" };
                if answer_only {
                    text.push_str(&format!("{label} {family} {step} {label_value}\n"));
                    continue;
                }
                let magnitude =
                    neural_stream_memory_ir_core::materialization::evaluation::frozen_magnitude(
                        family,
                        neural_stream_memory_ir_contracts_core::ItemCount::from_items(step),
                    );
                let scalar = if is_negative { -magnitude } else { magnitude };
                text.push_str(&format!("{label} {family} {step} {scalar} {label_value}\n"));
            }
        }
    }
    text
}

/// One complete synthetic pilot, tensor and transcript in `scratch`, as the
/// materialization tests write them: inputs only, never producer evidence.
fn synthetic_materialization(scratch: &Scratch) -> std::io::Result<[std::path::PathBuf; 3]> {
    type Partition = neural_stream_memory_ir_core::materialization::evaluation::Partition;
    let sections = [
        ("development", Partition::Development),
        ("selection", Partition::Selection),
        ("final", Partition::Final),
    ];
    let mut transcript =
        String::from("NEURAL_SCALAR_TRANSCRIPT_V1\ncompleted=1\nsteps=200\nsamples=32\nrate=0.4\n");
    for ordinal in 0..200 {
        transcript.push_str(&format!("{ordinal} 0.25 0.0\n"));
    }
    let mut pilot = String::from("NEURAL_SCALAR_PILOT_V1\n");
    pilot.push_str(&pilot_rows("training", &[0, 2, 4, 6], false));
    for (label, partition) in sections {
        pilot.push_str(&pilot_rows(
            label,
            &partition.families().unwrap_or([0, 0]),
            false,
        ));
    }
    pilot.push_str("NEAREST\n");
    for (label, partition) in sections {
        pilot.push_str(&pilot_rows(
            label,
            &partition.families().unwrap_or([0, 0]),
            true,
        ));
    }
    pilot.push_str(&format!("tensor-bytes {}\n", TENSOR.len()));
    pilot.push_str(&format!("transcript-bytes {}\n", transcript.len()));
    pilot.push_str("SCALAR_PILOT_WRITTEN execution_authentication=external promotion=denied\n");
    let paths = [
        scratch.0.join("pilot.txt"),
        scratch.0.join("tensor.txt"),
        scratch.0.join("transcript.txt"),
    ];
    for (path, text) in paths.iter().zip([pilot, String::from(TENSOR), transcript]) {
        std::fs::write(path, text)?;
    }
    Ok(paths)
}

// A FIFO at the pilot, tensor or transcript path is refused without waiting
// for a writer; the same synthetic inputs as regular files pass.
#[test]
fn materialization_paths_are_regular_files() -> TestResult {
    let scratch = Scratch::new("materialization")?;
    let [pilot, tensor, transcript] = synthetic_materialization(&scratch)?;
    let output = scratch.0.join("output");
    std::fs::create_dir(&output)?;
    let materialization = std::path::Path::new("materialization");
    let (code, stdout, stderr) = run(
        &scratch,
        &[materialization, &pilot, &tensor, &transcript, &output],
    )?;
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
    let campaign: serde_json::Value = serde_json::from_slice(&stdout)?;
    assert_eq!(campaign["all_passed"], true, "{campaign}");

    let fifo = scratch.fifo("fifo")?;
    for (arguments, failure) in [
        ([fifo.as_path(), &tensor, &transcript], "Dataset"),
        ([pilot.as_path(), &fifo, &transcript], "Product"),
        ([pilot.as_path(), &tensor, &fifo], "Product"),
    ] {
        let outcome = run(
            &scratch,
            &[
                materialization,
                arguments[0],
                arguments[1],
                arguments[2],
                &output,
            ],
        )?;
        assert_eq!(outcome, refusal(failure), "{arguments:?}");
    }
    Ok(())
}
