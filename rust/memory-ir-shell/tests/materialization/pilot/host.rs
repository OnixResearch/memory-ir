//! Injected dataset, store, evaluator, and rebuild host controls.

use super::*;

#[test]
fn dataset_port_fails_closed_without_a_complete_export() -> TestResult {
    let directory = workspace("closed-port")?;
    let absent = directory.join("absent.txt");
    let mut missing = PilotHost::new(Artifacts {
        pilot: absent.clone(),
        tensor: absent.clone(),
        transcript: absent.clone(),
        output: directory.clone(),
    });
    assert!(missing.observe().is_err());
    let incomplete = directory.join("incomplete.txt");
    std::fs::write(&incomplete, PILOT_HEADER).map_err(|error| error.to_string())?;
    let mut empty = PilotHost::new(Artifacts {
        pilot: incomplete,
        tensor: absent.clone(),
        transcript: absent,
        output: directory,
    });
    assert!(empty.observe().is_err());
    Ok(())
}

#[test]
fn dataset_port_admits_only_the_frozen_cohort() -> TestResult {
    let mut host = host("admit")?;
    let observation = host.observe().map_err(|_error| "observe".to_string())?;
    assert_eq!(observation.bytes, complete_pilot().len() as u64);
    assert_eq!(observation.training.len(), 32);
    assert_eq!(observation.cohorts.len(), 3);
    let mut drifted = observation.training.clone();
    drifted[0].scalar += 0.01;
    assert!(
        neural_stream_memory_ir_core::materialization::evaluation::admit_dataset(&drifted).is_err()
    );
    let mut wrong_family = observation.training.clone();
    wrong_family[0].family = 1;
    assert!(
        neural_stream_memory_ir_core::materialization::evaluation::admit_dataset(&wrong_family)
            .is_err()
    );
    Ok(())
}

#[test]
fn tensor_store_serves_complete_bytes_and_refuses_mismatch() -> TestResult {
    let mut host = host("serve")?;
    assert_eq!(
        host.serve(ProductRole::Tensor, TENSOR_BYTES),
        Ok(ServedProduct {
            role: ProductRole::Tensor,
            bytes: TENSOR.as_bytes().to_vec(),
        })
    );
    assert!(
        host.serve(ProductRole::Tensor, TENSOR_BYTES.saturating_add(1))
            .is_err()
    );
    assert!(
        host.serve(ProductRole::Transcript, TRANSCRIPT_BYTES)
            .is_ok()
    );
    assert_eq!(host.serves().len(), 2);
    Ok(())
}

#[test]
fn tensor_store_write_is_bounded_and_reported() -> TestResult {
    let directory = workspace("write-port")?;
    let mut host = PilotHost::new(Artifacts {
        pilot: directory.join("unused-pilot.txt"),
        tensor: directory.join("unused-tensor.txt"),
        transcript: directory.join("unused-transcript.txt"),
        output: directory.clone(),
    });
    let written = host
        .write(ProductRole::Tensor, TENSOR)
        .map_err(|_error| "write".to_string())?;
    assert_eq!(written.bytes, TENSOR_BYTES);
    assert!(
        host.write(ProductRole::Transcript, &"x".repeat(16_385))
            .is_err()
    );
    assert_eq!(host.writes(), [ProductRole::Tensor]);
    let mut unbound = PilotHost::new(Artifacts {
        pilot: directory.join("unused.txt"),
        tensor: directory.join("unused.txt"),
        transcript: directory.join("unused.txt"),
        output: directory.join("absent-directory"),
    });
    assert!(unbound.write(ProductRole::Tensor, TENSOR).is_err());
    Ok(())
}

#[test]
fn evaluator_keeps_the_three_arms_separate() -> TestResult {
    let mut host = host("evaluator")?;
    let corpus: Vec<Retained> =
        neural_stream_memory_ir_core::materialization::evaluation::training_corpus();
    let parameters = TensorParameters {
        weight: 0.125,
        bias: -0.0625,
    };
    let request = |arm: ArmKind| EvaluationRequest {
        partition: Partition::Development,
        family: 1,
        step_index: 1,
        scalar: 0.1125,
        positive_label: true,
        arm,
        parameters,
        training: &corpus,
    };
    let base = host
        .probability(request(ArmKind::NoMemory))
        .map_err(|_error| "base".to_string())?;
    let explicit = host
        .probability(request(ArmKind::ExplicitMemory))
        .map_err(|_error| "explicit".to_string())?;
    let adapter = host
        .probability(request(ArmKind::Adapter))
        .map_err(|_error| "adapter".to_string())?;
    assert_eq!(base, 0.5);
    assert_eq!(explicit, 1.0);
    assert!(adapter < 0.5);
    assert_eq!(host.evaluations(), 3);
    Ok(())
}

#[test]
fn rebuild_observation_is_never_a_promotion() -> TestResult {
    let mut host = host("rebuild")?;
    let request = RebuildRequest {
        manifest: identity(1),
        decision: identity(0x41),
        sources: identity(3),
        current_time: 10,
        valid_until: 20,
    };
    let observation = host
        .rebuild(request)
        .map_err(|_error| "rebuild".to_string())?;
    assert!(!observation.verified);
    assert!(!observation.promoted);
    assert_ne!(observation.derivative, request.manifest);
    assert_eq!(observation.sources, request.sources);
    assert!(
        host.rebuild(RebuildRequest {
            valid_until: 10,
            ..request
        })
        .is_err()
    );
    let absent = RebuildRequest {
        manifest: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]),
        ..request
    };
    assert!(host.rebuild(absent).is_err());
    assert_eq!(host.rebuilds(), 1);
    Ok(())
}

#[test]
fn rebuild_refuses_an_absent_decision_or_source_cohort() -> TestResult {
    let mut host = host("rebuild-absent")?;
    let request = RebuildRequest {
        manifest: identity(1),
        decision: identity(0x41),
        sources: identity(3),
        current_time: 10,
        valid_until: 20,
    };
    let absent = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    for refused in [
        RebuildRequest {
            decision: absent,
            ..request
        },
        RebuildRequest {
            sources: absent,
            ..request
        },
    ] {
        assert_eq!(host.rebuild(refused), Err(PortFailure::AuthorityRevoked));
    }
    assert_eq!(host.rebuilds(), 0);
    let observation = host
        .rebuild(request)
        .map_err(|_error| "rebuild".to_string())?;
    assert_eq!(observation.sources, request.sources);
    assert_eq!(host.rebuilds(), 1);
    Ok(())
}

/// One frozen held-out cohort as a dataset port would observe it.
fn observed_cohort(
    partition: Partition,
) -> TestResult<neural_stream_memory_ir_shell::materialization::CohortObservation> {
    let cohort =
        neural_stream_memory_ir_core::materialization::evaluation::frozen_cohort(partition)
            .map_err(|error| format!("{error:?}"))?;
    Ok(
        neural_stream_memory_ir_shell::materialization::CohortObservation {
            partition,
            rows: cohort.rows().to_vec(),
        },
    )
}

#[test]
fn held_out_cohorts_are_admitted_only_in_frozen_order() -> TestResult {
    let cohorts = [
        observed_cohort(Partition::Development)?,
        observed_cohort(Partition::Selection)?,
        observed_cohort(Partition::Final)?,
    ];
    let admitted =
        neural_stream_memory_ir_shell::materialization::fixture::report::admitted_cohorts(&cohorts)
            .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        admitted
            .iter()
            .map(|(partition, _rows)| *partition)
            .collect::<Vec<_>>(),
        [
            Partition::Development,
            Partition::Selection,
            Partition::Final
        ]
    );
    for order in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let reordered = order.map(|index| cohorts[index].clone());
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::fixture::report::admitted_cohorts(
                &reordered
            ),
            Err(neural_stream_memory_ir_shell::materialization::fixture::Failure::Dataset),
            "{order:?}"
        );
    }
    Ok(())
}

#[test]
fn campaign_refuses_held_out_sections_out_of_frozen_order() -> TestResult {
    let artifacts = artifacts("reordered-sections")?;
    let reversed = [
        ("final", Partition::Final),
        ("selection", Partition::Selection),
        ("development", Partition::Development),
    ];
    std::fs::write(&artifacts.pilot, pilot_in_order(reversed))
        .map_err(|error| error.to_string())?;
    assert_eq!(
        evaluate(artifacts),
        Err(neural_stream_memory_ir_shell::materialization::fixture::Failure::Dataset)
    );
    Ok(())
}

/// Replace the only occurrence of `from` in `text`.
fn replaced(text: &str, from: &str, to: &str) -> TestResult<String> {
    if text.matches(from).count() != 1 {
        return Err(format!("{from:?} does not occur exactly once"));
    }
    Ok(text.replacen(from, to, 1))
}

#[test]
fn pilot_parser_accepts_only_the_producer_grammar() -> TestResult {
    let parse = neural_stream_memory_ir_shell::materialization::fixture::inputs::parse_pilot;
    let complete = complete_pilot();
    let rows = parse(&complete).map_err(|error| format!("{error:?}"))?;
    assert_eq!(rows.training.len(), 32);
    assert_eq!(
        rows.cohorts
            .iter()
            .map(|(partition, cohort)| (*partition, cohort.len()))
            .collect::<Vec<_>>(),
        [
            (Partition::Development, 16),
            (Partition::Selection, 16),
            (Partition::Final, 16)
        ]
    );
    assert_eq!(rows.nearest.len(), 48);
    assert_eq!(rows.tensor_bytes, Some(TENSOR_BYTES));
    assert_eq!(rows.transcript_bytes, Some(TRANSCRIPT_BYTES));
    let row = "training 0 1 -0.0125 0.0\n";
    let positive = "training 0 1 0.0125 1.0\n";
    let tensor = format!("tensor-bytes {TENSOR_BYTES}\n");
    let transcript = format!("transcript-bytes {TRANSCRIPT_BYTES}\n");
    let trailer = "SCALAR_PILOT_WRITTEN execution_authentication=external promotion=denied\n";
    let cases = [
        (PILOT_HEADER, String::new()),
        (PILOT_HEADER, "NEURAL_SCALAR_PILOT_V2\n".to_owned()),
        ("NEAREST\n", String::new()),
        ("NEAREST\n", "garbage line\nNEAREST\n".to_owned()),
        ("NEAREST\n", "NEAREST_V2\n".to_owned()),
        (trailer, String::new()),
        (
            trailer,
            "SCALAR_PILOT_WRITTEN execution_authentication=internal promotion=granted\n".to_owned(),
        ),
        (trailer, format!("{trailer}{trailer}")),
        (row, String::new()),
        (row, format!("{row}{row}")),
        (row, "training 0 1 -0.0125 0.0 EXTRA TOKENS\n".to_owned()),
        (row, "training 0 1 -0.0125\n".to_owned()),
        (row, "training  0 1 -0.0125 0.0\n".to_owned()),
        (row, "training 0 1 -0.0125 0.0\r\n".to_owned()),
        (row, "training 0 1 inf 0.0\n".to_owned()),
        (row, format!("training 0 1 -1{}.0 0.0\n", "0".repeat(400))),
        (row, "training 0 1 -1.25e-2 0.0\n".to_owned()),
        (row, "training +0 1 -0.0125 0.0\n".to_owned()),
        (row, "training 0 01 -0.0125 0.0\n".to_owned()),
        (row, "training 0 0 -0.0125 0.0\n".to_owned()),
        (row, "training 0 5 -0.0125 0.0\n".to_owned()),
        (
            "development 1 1 -0.1125 0.0\n",
            "selection 1 1 -0.1125 0.0\n".to_owned(),
        ),
        (positive, "training 0 1 0.0125 0.6\n".to_owned()),
        (positive, "training 0 1 0.0125 1\n".to_owned()),
        ("final 9 4 1.0\n", "final 9 99 1.0\n".to_owned()),
        ("final 9 4 1.0\n", "final 9 4 0.0\n".to_owned()),
        ("development 1 1 0.0\n", "development 1 1 1.0\n".to_owned()),
        ("final 9 4 1.0\n", "final 9 4 1.0 EXTRA\n".to_owned()),
        ("development 1 1 0.0\n", "development 3 1 0.0\n".to_owned()),
        ("development 1 1 0.0\n", "selection 1 1 0.0\n".to_owned()),
        (
            "development 1 1 0.0\ndevelopment 1 2 0.0\n",
            "development 1 2 0.0\ndevelopment 1 1 0.0\n".to_owned(),
        ),
        (&tensor, format!("tensor-bytes 7\n{tensor}")),
        (&tensor, format!("{tensor}tensor-bytes 7\n")),
        (&tensor, format!("tensor-bytes {TENSOR_BYTES} 7\n")),
        (&tensor, format!("transcript-bytes {TENSOR_BYTES}\n")),
        (&transcript, String::new()),
    ];
    for (from, to) in cases {
        assert_eq!(
            parse(&replaced(&complete, from, &to)?),
            Err(neural_stream_memory_ir_shell::materialization::fixture::Failure::Input),
            "{from:?} -> {to:?}"
        );
    }
    let unterminated = complete.strip_suffix('\n').ok_or("final newline")?;
    assert_eq!(
        parse(unterminated),
        Err(neural_stream_memory_ir_shell::materialization::fixture::Failure::Input)
    );
    Ok(())
}

#[test]
fn campaign_refuses_a_pilot_the_producer_never_writes() -> TestResult {
    let artifacts = artifacts("forged-trailer")?;
    let forged = replaced(
        &complete_pilot(),
        "SCALAR_PILOT_WRITTEN execution_authentication=external promotion=denied\n",
        "SCALAR_PILOT_WRITTEN execution_authentication=internal promotion=granted\n",
    )?;
    std::fs::write(&artifacts.pilot, forged).map_err(|error| error.to_string())?;
    assert_eq!(
        evaluate(artifacts),
        Err(neural_stream_memory_ir_shell::materialization::fixture::Failure::Dataset)
    );
    Ok(())
}

/// Contents of a file outside the output directory that no write may reach.
const OUTSIDE: &[u8] = b"contents outside the private output directory\n";

/// A store writing into `output`; it reads nothing.
fn writer(output: std::path::PathBuf) -> PilotHost {
    PilotHost::new(Artifacts {
        pilot: output.join("unused-pilot.txt"),
        tensor: output.join("unused-tensor.txt"),
        transcript: output.join("unused-transcript.txt"),
        output,
    })
}

/// A fresh empty output directory beside one file outside it.
fn write_case(name: &str) -> TestResult<(std::path::PathBuf, std::path::PathBuf)> {
    let directory = workspace(name)?;
    let output = directory.join("output");
    if output.exists() {
        std::fs::remove_dir_all(&output).map_err(|error| error.to_string())?;
    }
    std::fs::create_dir(&output).map_err(|error| error.to_string())?;
    let outside = directory.join("outside.txt");
    std::fs::write(&outside, OUTSIDE).map_err(|error| error.to_string())?;
    Ok((output, outside))
}

#[test]
fn product_writes_never_reach_a_file_outside_the_output_directory() -> TestResult {
    let (output, outside) = write_case("write-symlink")?;
    let product = output.join("tensor.txt");
    std::os::unix::fs::symlink(&outside, &product).map_err(|error| error.to_string())?;
    let mut host = writer(output);
    assert_eq!(
        host.write(ProductRole::Tensor, TENSOR),
        Err(PortFailure::Unavailable)
    );
    assert!(host.writes().is_empty());
    assert!(
        std::fs::symlink_metadata(&product)
            .map_err(|error| error.to_string())?
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        std::fs::read(&outside).map_err(|error| error.to_string())?,
        OUTSIDE
    );
    let (output, outside) = write_case("write-hard-link")?;
    std::fs::hard_link(&outside, output.join("tensor.txt")).map_err(|error| error.to_string())?;
    assert_eq!(
        writer(output).write(ProductRole::Tensor, TENSOR),
        Err(PortFailure::Unavailable)
    );
    assert_eq!(
        std::fs::read(&outside).map_err(|error| error.to_string())?,
        OUTSIDE
    );
    let (output, _outside) = write_case("write-linked-directory")?;
    let link = output.with_file_name("linked-output");
    if std::fs::symlink_metadata(&link).is_ok() {
        std::fs::remove_file(&link).map_err(|error| error.to_string())?;
    }
    std::os::unix::fs::symlink(&output, &link).map_err(|error| error.to_string())?;
    let mut slashed = link.clone().into_os_string();
    slashed.push("/");
    for linked in [link, std::path::PathBuf::from(slashed)] {
        assert_eq!(
            writer(linked).write(ProductRole::Tensor, TENSOR),
            Err(PortFailure::Unavailable)
        );
    }
    assert!(!output.join("tensor.txt").exists());
    let (output, _outside) = write_case("write-replace")?;
    std::fs::write(output.join("tensor.txt"), "x".repeat(200))
        .map_err(|error| error.to_string())?;
    let mut host = writer(output.clone());
    let written = host
        .write(ProductRole::Tensor, TENSOR)
        .map_err(|_error| "write".to_string())?;
    assert_eq!(written.bytes, TENSOR_BYTES);
    assert_eq!(host.writes(), [ProductRole::Tensor]);
    assert_eq!(
        std::fs::read(output.join("tensor.txt")).map_err(|error| error.to_string())?,
        TENSOR.as_bytes()
    );
    let (output, _outside) = write_case("write-only-directory")?;
    std::fs::set_permissions(
        &output,
        <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o300),
    )
    .map_err(|error| error.to_string())?;
    let written = writer(output.clone()).write(ProductRole::Tensor, TENSOR);
    std::fs::set_permissions(
        &output,
        <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o700),
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(written.map(|product| product.bytes), Ok(TENSOR_BYTES));
    Ok(())
}

#[test]
fn product_write_refuses_a_fifo_without_blocking() -> TestResult {
    let (output, _outside) = write_case("write-fifo")?;
    let fifo = output.join("tensor.txt");
    rustix::fs::mkfifoat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
    )
    .map_err(|error| error.to_string())?;
    let (sender, receiver) = std::sync::mpsc::channel();
    let unread = output.clone();
    std::thread::spawn(move || {
        let _ = sender.send(writer(unread).write(ProductRole::Tensor, TENSOR));
    });
    let written = receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .map_err(|_error| "the write blocked on a FIFO".to_string())?;
    assert_eq!(written, Err(PortFailure::Unavailable));
    // With a reader present the open succeeds; the leaf is still no regular file.
    let reader = rustix::fs::open(
        &fifo,
        rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(
        writer(output).write(ProductRole::Tensor, TENSOR),
        Err(PortFailure::Unavailable)
    );
    drop(reader);
    Ok(())
}

#[test]
fn write_control_fails_when_the_product_is_a_link_out_of_the_directory() -> TestResult {
    let mut artifacts = artifacts("write-control-symlink")?;
    let (output, outside) = write_case("write-control-output")?;
    std::os::unix::fs::symlink(&outside, output.join("tensor.txt"))
        .map_err(|error| error.to_string())?;
    artifacts.output = output;
    let campaign = evaluate(artifacts).map_err(|error| format!("{error:?}"))?;
    let control = campaign
        .controls
        .iter()
        .find(|row| row.name == "product-write-port-bounded")
        .ok_or("write control")?;
    assert!(!control.is_passed);
    assert!(!campaign.all_passed);
    assert_eq!(
        std::fs::read(&outside).map_err(|error| error.to_string())?,
        OUTSIDE
    );
    Ok(())
}

#[test]
fn write_control_reports_a_missing_output_directory_as_failed() -> TestResult {
    let missing = workspace("write-control-missing")?.join("missing-output");
    if missing.exists() {
        std::fs::remove_dir_all(&missing).map_err(|error| error.to_string())?;
    }
    assert!(
        !neural_stream_memory_ir_shell::materialization::fixture::inputs::write_control(&missing)
    );
    assert!(!missing.exists());
    Ok(())
}

/// A fresh FIFO in one test directory.
fn fifo(name: &str) -> TestResult<std::path::PathBuf> {
    let path = workspace(name)?.join("input.fifo");
    if std::fs::symlink_metadata(&path).is_ok() {
        std::fs::remove_file(&path).map_err(|error| error.to_string())?;
    }
    rustix::fs::mkfifoat(
        rustix::fs::CWD,
        &path,
        rustix::fs::Mode::from_raw_mode(0o600),
    )
    .map_err(|error| error.to_string())?;
    Ok(path)
}

/// Bytes this thread has read so far, from its own I/O accounting.
fn thread_read_bytes() -> TestResult<u64> {
    let io = std::fs::read_to_string("/proc/thread-self/io").map_err(|error| error.to_string())?;
    io.lines()
        .find_map(|line| line.strip_prefix("rchar: "))
        .ok_or("no rchar line")?
        .parse()
        .map_err(|error: std::num::ParseIntError| error.to_string())
}

// An 8 MiB regular file at the tensor, transcript or pilot path is refused,
// and each read stops one byte past its bound instead of reading the file
// whole.
#[test]
fn product_and_pilot_reads_stop_one_byte_past_their_bound() -> TestResult {
    let directory = workspace("bounded-reads")?;
    let oversized = directory.join("oversized.txt");
    std::fs::write(&oversized, vec![b'A'; 8 << 20]).map_err(|error| error.to_string())?;
    let mut host = PilotHost::new(Artifacts {
        pilot: oversized.clone(),
        tensor: oversized.clone(),
        transcript: oversized,
        output: directory,
    });
    let before = thread_read_bytes()?;
    assert_eq!(
        host.serve(ProductRole::Tensor, TENSOR_BYTES),
        Err(PortFailure::Unavailable)
    );
    assert_eq!(
        host.serve(ProductRole::Transcript, TRANSCRIPT_BYTES),
        Err(PortFailure::Unavailable)
    );
    assert_eq!(host.observe(), Err(PortFailure::Unavailable));
    // The pilot bound (64 KiB) plus the two products, the three extra bytes
    // and one read of the accounting file itself.
    let read = thread_read_bytes()? - before;
    assert!(read < 1 << 17, "{read} bytes read");
    Ok(())
}

// A FIFO at the tensor, transcript or pilot path is refused before any byte
// is read, without waiting for a writer.
#[test]
fn product_and_pilot_reads_refuse_a_fifo_without_blocking() -> TestResult {
    let path = fifo("fifo-reads")?;
    let mut host = PilotHost::new(Artifacts {
        pilot: path.clone(),
        tensor: path.clone(),
        transcript: path,
        output: workspace("fifo-reads")?,
    });
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send((
            host.serve(ProductRole::Tensor, TENSOR_BYTES),
            host.serve(ProductRole::Transcript, TRANSCRIPT_BYTES),
            host.observe(),
        ));
    });
    let reads = receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .map_err(|_error| "a read blocked on a FIFO".to_string())?;
    assert_eq!(
        reads.0.map(|served| served.bytes.len()),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(
        reads.1.map(|served| served.bytes.len()),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(
        reads.2.map(|_observed| ()),
        Err(PortFailure::MissingCapability)
    );
    Ok(())
}

#[test]
fn store_refuses_a_product_above_its_role_ceiling() -> TestResult {
    let directory = workspace("product-ceiling")?;
    let tensor = directory.join("tensor.txt");
    let transcript = directory.join("transcript.txt");
    let mut host = PilotHost::new(Artifacts {
        pilot: directory.join("unused-pilot.txt"),
        tensor: tensor.clone(),
        transcript: transcript.clone(),
        output: directory.clone(),
    });
    for (role, path, ceiling) in [
        (ProductRole::Tensor, &tensor, 128_usize),
        (ProductRole::Transcript, &transcript, 16_384),
    ] {
        std::fs::write(path, "x".repeat(ceiling + 1)).map_err(|error| error.to_string())?;
        assert_eq!(
            host.serve(role, ceiling as u64 + 1),
            Err(PortFailure::Unavailable)
        );
        std::fs::write(path, "x".repeat(ceiling)).map_err(|error| error.to_string())?;
        assert_eq!(
            host.serve(role, ceiling as u64)
                .map(|served| served.bytes.len()),
            Ok(ceiling)
        );
    }
    assert_eq!(
        host.serves(),
        [ProductRole::Tensor, ProductRole::Transcript]
    );
    Ok(())
}

#[test]
fn dataset_port_refuses_a_pilot_longer_than_its_bound() -> TestResult {
    let limit = usize::try_from(
        neural_stream_memory_ir_shell::materialization::fixture::ports::PILOT_LIMIT_BYTES,
    )
    .map_err(|error| error.to_string())?;
    let directory = workspace("pilot-limit")?;
    let pilot = directory.join("pilot.txt");
    let mut host = PilotHost::new(Artifacts {
        pilot: pilot.clone(),
        tensor: directory.join("unused-tensor.txt"),
        transcript: directory.join("unused-transcript.txt"),
        output: directory.clone(),
    });
    let complete = complete_pilot();
    for (length, is_admitted) in [(limit, true), (limit + 1, false)] {
        // Zeros after the point keep the scalar's value and the grammar.
        let padding = "0".repeat(length - complete.len());
        let padded = replaced(
            &complete,
            "training 0 1 -0.0125 0.0\n",
            &format!("training 0 1 -0.0125{padding} 0.0\n"),
        )?;
        assert_eq!(padded.len(), length);
        std::fs::write(&pilot, padded).map_err(|error| error.to_string())?;
        assert_eq!(host.observe().is_ok(), is_admitted, "{length}");
    }
    Ok(())
}

#[test]
fn empty_pilot_or_output_paths_are_refused_without_a_panic() -> TestResult {
    let complete = artifacts("empty-paths")?;
    for (pilot, output) in [
        (std::path::PathBuf::new(), complete.output.clone()),
        (complete.pilot.clone(), std::path::PathBuf::new()),
    ] {
        assert_eq!(
            evaluate(Artifacts {
                pilot,
                output,
                ..complete.clone()
            }),
            Err(neural_stream_memory_ir_shell::materialization::fixture::Failure::Input)
        );
    }
    let mut host = PilotHost::new(Artifacts {
        pilot: std::path::PathBuf::new(),
        tensor: std::path::PathBuf::new(),
        transcript: std::path::PathBuf::new(),
        output: std::path::PathBuf::new(),
    });
    assert_eq!(host.observe(), Err(PortFailure::MissingCapability));
    assert_eq!(
        host.write(ProductRole::Tensor, TENSOR),
        Err(PortFailure::Unavailable)
    );
    Ok(())
}

#[test]
fn an_empty_product_is_never_complete() -> TestResult {
    let artifacts = artifacts("empty-product")?;
    std::fs::write(&artifacts.tensor, b"").map_err(|error| error.to_string())?;
    let mut host = PilotHost::new(artifacts.clone());
    assert_eq!(
        host.serve(ProductRole::Tensor, 0),
        Err(PortFailure::Unavailable)
    );
    assert!(host.serves().is_empty());
    let pilot = replaced(
        &complete_pilot(),
        &format!("tensor-bytes {TENSOR_BYTES}\n"),
        "tensor-bytes 0\n",
    )?;
    std::fs::write(&artifacts.pilot, pilot).map_err(|error| error.to_string())?;
    assert_eq!(
        evaluate(artifacts),
        Err(neural_stream_memory_ir_shell::materialization::fixture::Failure::Product)
    );
    Ok(())
}

#[test]
fn one_host_writes_at_most_two_products() -> TestResult {
    let (output, _outside) = write_case("write-count")?;
    let mut host = writer(output);
    assert!(host.write(ProductRole::Tensor, TENSOR).is_ok());
    assert!(host.write(ProductRole::Transcript, "transcript\n").is_ok());
    assert_eq!(
        host.write(ProductRole::Tensor, TENSOR),
        Err(PortFailure::Unavailable)
    );
    assert_eq!(
        host.writes(),
        [ProductRole::Tensor, ProductRole::Transcript]
    );
    Ok(())
}

#[test]
fn evaluator_refuses_a_value_that_is_no_probability() -> TestResult {
    let mut host = host("evaluator-range")?;
    let corpus: Vec<Retained> =
        neural_stream_memory_ir_core::materialization::evaluation::training_corpus();
    let request = |weight: f64, bias: f64, scalar: f64| EvaluationRequest {
        partition: Partition::Development,
        family: 1,
        step_index: 1,
        scalar,
        positive_label: true,
        arm: ArmKind::Adapter,
        parameters: TensorParameters { weight, bias },
        training: &corpus,
    };
    for (weight, bias, scalar) in [
        (f64::NAN, -0.0625, 0.1125),
        (0.125, f64::NAN, 0.1125),
        (0.125, -0.0625, f64::NAN),
    ] {
        assert_eq!(
            host.probability(request(weight, bias, scalar)),
            Err(PortFailure::Unavailable)
        );
    }
    let value = host
        .probability(request(0.125, -0.0625, 0.1125))
        .map_err(|_error| "probability".to_string())?;
    assert!((0.0..=1.0).contains(&value));
    assert_eq!(host.evaluations(), 4);
    Ok(())
}

#[test]
fn a_second_session_on_one_host_cannot_fence_again() -> TestResult {
    let mut host = host("fence-once")?;
    let mut state = session()?;
    while state.command().is_some() {
        let (attempt, next) = run_step(&mut host, state);
        assert!(attempt.failure.is_none());
        state = next;
    }
    let second = session()?;
    let (attempt, after) = run_step(&mut host, second.clone());
    assert_eq!(
        attempt.failure,
        Some(Failure::EffectUnknown(PortFailure::Unavailable))
    );
    assert_eq!(after.observations(), second.observations());
    assert_eq!(host.fenced(), 1);
    Ok(())
}

#[test]
fn cohort_rows_refuses_a_partition_the_cohorts_lack() -> TestResult {
    let cohorts =
        neural_stream_memory_ir_shell::materialization::fixture::report::admitted_cohorts(&[
            observed_cohort(Partition::Development)?,
            observed_cohort(Partition::Selection)?,
            observed_cohort(Partition::Final)?,
        ])
        .map_err(|error| format!("{error:?}"))?;
    for partition in [
        Partition::Development,
        Partition::Selection,
        Partition::Final,
    ] {
        let rows = neural_stream_memory_ir_shell::materialization::fixture::report::cohort_rows(
            &cohorts, partition,
        )
        .map_err(|error| format!("{error:?}"))?;
        assert_eq!(rows.len(), 16);
        let without: neural_stream_memory_ir_shell::materialization::fixture::inputs::Cohorts =
            cohorts
                .iter()
                .filter(|(entry, _rows)| *entry != partition)
                .cloned()
                .collect();
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::fixture::report::cohort_rows(
                &without, partition,
            ),
            Err(neural_stream_memory_ir_shell::materialization::fixture::Failure::Dataset)
        );
    }
    Ok(())
}

#[test]
fn an_empty_partition_is_refused_unmeasured() -> TestResult {
    let mut host = host("empty-partition")?;
    let corpus: Vec<Retained> =
        neural_stream_memory_ir_core::materialization::evaluation::training_corpus();
    let parameters = TensorParameters {
        weight: 0.125,
        bias: -0.0625,
    };
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::fixture::report::measure_partition(
            &mut host,
            Partition::Final,
            &[],
            &corpus,
            parameters,
        ),
        Err(neural_stream_memory_ir_shell::materialization::fixture::Failure::Control)
    );
    assert_eq!(host.evaluations(), 0);
    let rows = observed_cohort(Partition::Final)?.rows;
    assert!(
        neural_stream_memory_ir_shell::materialization::fixture::report::measure_partition(
            &mut host,
            Partition::Final,
            &rows,
            &corpus,
            parameters,
        )
        .is_ok()
    );
    Ok(())
}
