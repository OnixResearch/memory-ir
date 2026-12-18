fn framed_mode(bytes: &[u8]) -> Result<super::ReleaseMode, String> {
    let (reader, writer) = cloexec_pipe().expect("anonymous FIFO");
    if !bytes.is_empty() {
        assert_eq!(
            rustix::io::write(&writer, bytes).expect("write frame"),
            bytes.len()
        );
    }
    drop(writer);
    super::frame::read_mode_from(reader, std::time::Duration::from_millis(100))
}

/// An anonymous FIFO whose ends close on exec, so a process another test
/// starts while a writer is open cannot keep that writer, and with it the end
/// of file a frame read waits for, after its exec.
fn cloexec_pipe() -> rustix::io::Result<(rustix::fd::OwnedFd, rustix::fd::OwnedFd)> {
    rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC)
}

#[test]
fn fd0_requires_readonly_fifo_one_byte_and_eof_before_mode() {
    assert_eq!(
        framed_mode(&[0x01]).expect("parent release"),
        super::ReleaseMode::Offline
    );
    assert_eq!(
        framed_mode(&[0x02]).expect("descriptor release"),
        super::ReleaseMode::SourceIdentity
    );
    for bytes in [&[][..], &[0][..], &[3][..], &[1, 2][..], &[2, 1][..]] {
        assert!(
            framed_mode(bytes).is_err(),
            "malformed FIFO frame must be refused"
        );
    }
    let null = std::fs::File::open("/dev/null").expect("non-FIFO descriptor");
    assert!(super::frame::read_mode_from(null, std::time::Duration::from_millis(10)).is_err());
    let (reader, writer) = cloexec_pipe().expect("FIFO with writable end");
    assert!(super::frame::read_mode_from(&writer, std::time::Duration::from_millis(10)).is_err());
    drop(reader);
    drop(writer);
    let (reader, writer) = cloexec_pipe().expect("FIFO with held writer");
    rustix::io::write(&writer, &[0x01]).expect("release byte without EOF");
    assert_eq!(
        super::frame::read_mode_from(reader, std::time::Duration::from_millis(40))
            .expect_err("open writer must time out"),
        "offline evaluator FD0 frame deadline exceeded"
    );
    drop(writer);
}

#[test]
fn timer_expiry_wins_even_when_fifo_eof_is_also_ready() {
    let (reader, writer) = cloexec_pipe().expect("anonymous FIFO");
    assert_eq!(rustix::io::write(&writer, &[0x01]).expect("first byte"), 1);
    let timer = super::frame::arm_timer(std::time::Duration::from_millis(250))
        .expect("single monotonic timer");
    assert_eq!(
        super::frame::read_byte(&reader, &timer).expect("first byte before deadline"),
        Some(0x01)
    );
    let mut expired = [rustix::event::PollFd::new(
        &timer,
        rustix::event::PollFlags::IN,
    )];
    assert_eq!(
        rustix::event::poll(&mut expired, None).expect("wait for timer expiry"),
        1
    );
    assert_eq!(
        super::frame::read_byte(&reader, &timer)
            .expect_err("first byte must not rearm deadline while writer remains open"),
        "offline evaluator FD0 frame deadline exceeded"
    );
    drop(writer);
    assert_eq!(
        super::frame::read_byte(&reader, &timer)
            .expect_err("timer expiry must win against ready FIFO EOF"),
        "offline evaluator FD0 frame deadline exceeded"
    );
    assert_eq!(
        super::frame::check_timer(&timer).expect_err("final check observes expired deadline"),
        "offline evaluator FD0 frame deadline exceeded"
    );
}

#[test]
fn receipt_rejects_operation_image_and_compile_source_mismatch() {
    let commit = "a".repeat(40);
    let tree = "b".repeat(40);
    let clock = serde_json::json!({
        "source_commit": commit, "source_tree_oid": tree,
        "source_certificate_tag_oid": "c".repeat(40),
        "source_build_manifest_sha256": "d".repeat(64),
        "boot_id": "synthetic-boot", "start_wall_unix_ns": 100
    });
    let raw_clock = serde_json::to_vec(&clock).expect("synthetic clock bytes");
    let mut receipt = serde_json::json!({
        "schema": "neural-stream.summary-zoom-offline-image.v1",
        "operation": "witness", "binary": "summary-zoom-final-evaluate",
        "source_commit": commit, "source_tree_oid": tree,
        "source_certificate_tag_oid": "c".repeat(40),
        "source_build_manifest_sha256": "d".repeat(64),
        "boot_id": "synthetic-boot",
        "clock_sha256": super::super::sha256(&raw_clock),
        "executable_sha256": "e".repeat(64), "executable_dev": 1,
        "executable_ino": 2, "pid": 3, "starttime": "4", "observed_wall_unix_ns": 101
    });
    let check = |value: &serde_json::Value, operation, source| {
        let decoded = serde_json::from_value(value.clone()).expect("typed receipt fixture");
        super::verify_receipt_identity(&decoded, operation, source, &clock, &raw_clock)
    };
    let source = || super::Revision {
        commit: &commit,
        tree: &tree,
    };
    assert!(check(&receipt, super::EvaluatorAction::Witness, source()).is_ok());
    assert!(check(&receipt, super::EvaluatorAction::Seal, source()).is_err());
    assert!(
        check(
            &receipt,
            super::EvaluatorAction::Witness,
            super::Revision {
                commit: &tree,
                tree: &tree
            }
        )
        .is_err()
    );
    receipt["operation"] = serde_json::json!("seal");
    assert!(check(&receipt, super::EvaluatorAction::Witness, source()).is_err());
    receipt["operation"] = serde_json::json!("witness");
    receipt["binary"] = serde_json::json!("summary-zoom-final");
    assert!(check(&receipt, super::EvaluatorAction::Witness, source()).is_err());
    receipt["binary"] = serde_json::json!("summary-zoom-final-evaluate");
    receipt["clock_sha256"] = serde_json::json!("0".repeat(64));
    assert!(check(&receipt, super::EvaluatorAction::Witness, source()).is_err());
    receipt["clock_sha256"] = serde_json::json!(super::super::sha256(&raw_clock));
    for (name, tampered) in [
        ("schema", serde_json::json!("untrusted-schema")),
        ("source_commit", serde_json::json!("f".repeat(40))),
        ("source_tree_oid", serde_json::json!("f".repeat(40))),
        (
            "source_certificate_tag_oid",
            serde_json::json!("f".repeat(40)),
        ),
        (
            "source_build_manifest_sha256",
            serde_json::json!("f".repeat(64)),
        ),
        ("boot_id", serde_json::json!("untrusted-boot")),
        ("observed_wall_unix_ns", serde_json::json!(100)),
    ] {
        let mut altered = receipt.clone();
        altered[name] = tampered;
        assert!(
            check(&altered, super::EvaluatorAction::Witness, source()).is_err(),
            "tampered {name} must deny receipt authority"
        );
    }
}

// The supervisor's clock always carries a positive integer start, so a
// receipt cannot skip the start check through its absence.
#[test]
fn receipt_requires_the_clock_start_it_follows() {
    let commit = "a".repeat(40);
    let tree = "b".repeat(40);
    let check = |start: Option<serde_json::Value>, observed: u64| {
        let mut clock = serde_json::json!({
            "source_commit": commit, "source_tree_oid": tree,
            "source_certificate_tag_oid": "c".repeat(40),
            "source_build_manifest_sha256": "d".repeat(64),
            "boot_id": "synthetic-boot"
        });
        if let Some(start) = start {
            clock["start_wall_unix_ns"] = start;
        }
        let raw = serde_json::to_vec(&clock).expect("synthetic clock bytes");
        let receipt: super::ImageReceipt = serde_json::from_value(serde_json::json!({
            "schema": "neural-stream.summary-zoom-offline-image.v1",
            "operation": "witness", "binary": "summary-zoom-final-evaluate",
            "source_commit": commit, "source_tree_oid": tree,
            "source_certificate_tag_oid": "c".repeat(40),
            "source_build_manifest_sha256": "d".repeat(64),
            "boot_id": "synthetic-boot",
            "clock_sha256": super::super::sha256(&raw),
            "executable_sha256": "e".repeat(64), "executable_dev": 1,
            "executable_ino": 2, "pid": 3, "starttime": "4",
            "observed_wall_unix_ns": observed
        }))
        .expect("typed receipt fixture");
        super::verify_receipt_identity(
            &receipt,
            super::EvaluatorAction::Witness,
            super::Revision {
                commit: &commit,
                tree: &tree,
            },
            &clock,
            &raw,
        )
    };
    assert_eq!(check(Some(serde_json::json!(100)), 101), Ok(()));
    assert_eq!(
        check(Some(serde_json::json!(100)), 100),
        Err("offline evaluator executable image untrusted".to_string())
    );
    for start in [
        None,
        Some(serde_json::Value::Null),
        Some(serde_json::json!("100")),
        Some(serde_json::json!(0)),
        Some(serde_json::json!(-1)),
    ] {
        assert_eq!(
            check(start.clone(), 101),
            Err("offline source clock start_wall_unix_ns missing or not positive".to_string()),
            "{start:?}"
        );
    }
}
