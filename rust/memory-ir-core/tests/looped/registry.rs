#[test]
fn reviewed_pinned_source_is_admitted() -> Result<(), crate::support::Error> {
    let admission = neural_stream_memory_ir_core::looped::admit_source(
        &[crate::support::registration()],
        &crate::support::observation(),
    )?;
    assert_eq!(
        admission.member(),
        crate::support::Member::ThinkingCandidate
    );
    assert_eq!(admission.revision(), crate::support::commit());
    assert_eq!(admission.code(), crate::support::id(4));
    assert_eq!(admission.runtime(), crate::support::id(5));
    Ok(())
}

#[test]
fn revision_parsing_accepts_only_full_lowercase_commits() {
    let pin = neural_stream_memory_ir_core::looped::RevisionPin::parse;
    assert!(matches!(
        pin(crate::support::REVISION),
        neural_stream_memory_ir_core::looped::RevisionPin::Commit(_)
    ));
    // Each digit pair decodes to its own byte, high nibble first.
    assert_eq!(
        pin("0123456789abcdef0123456789abcdef01234567"),
        neural_stream_memory_ir_core::looped::RevisionPin::Commit([
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
            0xcd, 0xef, 0x01, 0x23, 0x45, 0x67,
        ])
    );
    for text in [
        "main",
        "",
        "3aaa2224253a92ca45cf2e3d427c360e1ef9c93",
        "3AAA2224253A92CA45CF2E3D427C360E1EF9C93D",
        "3aaa2224253a92ca45cf2e3d427c360e1ef9c93dz",
        "zaaa2224253a92ca45cf2e3d427c360e1ef9c93d",
    ] {
        assert_eq!(
            pin(text),
            neural_stream_memory_ir_core::looped::RevisionPin::Mutable,
            "{text}"
        );
    }
}

#[test]
fn source_drift_fails_closed() {
    let registry = [crate::support::registration()];
    let admit =
        |observation| neural_stream_memory_ir_core::looped::admit_source(&registry, &observation);
    let mut mutable = crate::support::observation();
    mutable.revision = neural_stream_memory_ir_core::looped::RevisionPin::parse("main");
    assert_eq!(admit(mutable), Err(crate::support::Error::MutableRevision));
    let mut moved = crate::support::observation();
    moved.revision = neural_stream_memory_ir_core::looped::RevisionPin::parse(
        "574fa66cb8bf5abdc979642d01cf2b79b16bfab1",
    );
    assert_eq!(admit(moved), Err(crate::support::Error::UnregisteredSource));
    let mut member = crate::support::observation();
    member.member = crate::support::Member::UpperBound;
    assert_eq!(
        admit(member),
        Err(crate::support::Error::UnregisteredSource)
    );
    let mut files = crate::support::observation();
    files.files = crate::support::id(9);
    assert_eq!(admit(files), Err(crate::support::Error::FilesChanged));
    let mut notice = crate::support::observation();
    notice.notice = None;
    assert_eq!(admit(notice), Err(crate::support::Error::NoticeMissing));
    let mut code = crate::support::observation();
    code.code = crate::support::id(9);
    assert_eq!(admit(code), Err(crate::support::Error::CodeChanged));
    let mut runtime = crate::support::observation();
    runtime.runtime = crate::support::id(9);
    assert_eq!(admit(runtime), Err(crate::support::Error::RuntimeDrift));
}

#[test]
fn missing_review_or_runtime_pin_blocks_admission() {
    let mut unreviewed = crate::support::registration();
    unreviewed.code = neural_stream_memory_ir_core::looped::CodeReview::Unreviewed;
    assert_eq!(
        neural_stream_memory_ir_core::looped::admit_source(
            &[unreviewed],
            &crate::support::observation()
        ),
        Err(crate::support::Error::CodeUnreviewed)
    );
    let mut unpinned = crate::support::registration();
    unpinned.runtime = neural_stream_memory_ir_core::looped::RuntimePin::Unpinned;
    assert_eq!(
        neural_stream_memory_ir_core::looped::admit_source(
            &[unpinned],
            &crate::support::observation()
        ),
        Err(crate::support::Error::RuntimeUnpinned)
    );
    let mut noticeless = crate::support::registration();
    noticeless.notice = None;
    assert_eq!(
        neural_stream_memory_ir_core::looped::admit_source(
            &[noticeless],
            &crate::support::observation()
        ),
        Err(crate::support::Error::NoticeMissing)
    );
}

// A frozen row without a license/notice identity admits nothing, even when the
// observation is equally absent: matching absence is not attribution.
#[test]
fn a_registration_without_a_notice_never_admits() {
    let mut unlicensed = crate::support::registration();
    unlicensed.notice = None;
    let mut observation = crate::support::observation();
    observation.notice = None;
    assert_eq!(
        neural_stream_memory_ir_core::looped::admit_source(&[unlicensed], &observation),
        Err(crate::support::Error::NoticeMissing)
    );
}

// The all-zero digest is the absent identity. A frozen row that binds it as the
// repository, file manifest, notice, reviewed code or runtime pin admits
// nothing, even when the observation reports the same absent identity.
#[test]
fn a_registration_binding_the_absent_identity_never_admits() {
    let absent = crate::support::id(0);
    let admit = |row, observation| {
        neural_stream_memory_ir_core::looped::admit_source(&[row], &observation).map(|admission| {
            (
                admission.member(),
                admission.revision(),
                admission.code(),
                admission.runtime(),
            )
        })
    };
    // Control: the same row and observation with every identity bound admit.
    assert_eq!(
        admit(
            crate::support::registration(),
            crate::support::observation()
        ),
        Ok((
            crate::support::Member::ThinkingCandidate,
            crate::support::commit(),
            crate::support::id(4),
            crate::support::id(5),
        ))
    );
    let mut row = crate::support::registration();
    let mut observation = crate::support::observation();
    row.repository = absent;
    observation.repository = absent;
    assert_eq!(
        admit(row, observation),
        Err(crate::support::Error::UnregisteredSource)
    );
    let mut row = crate::support::registration();
    let mut observation = crate::support::observation();
    row.files = absent;
    observation.files = absent;
    assert_eq!(
        admit(row, observation),
        Err(crate::support::Error::FilesChanged)
    );
    let mut row = crate::support::registration();
    let mut observation = crate::support::observation();
    row.notice = Some(absent);
    observation.notice = Some(absent);
    assert_eq!(
        admit(row, observation),
        Err(crate::support::Error::NoticeMissing)
    );
    let mut row = crate::support::registration();
    let mut observation = crate::support::observation();
    row.code = neural_stream_memory_ir_core::looped::CodeReview::Reviewed(absent);
    observation.code = absent;
    assert_eq!(
        admit(row, observation),
        Err(crate::support::Error::CodeUnreviewed)
    );
    let mut row = crate::support::registration();
    let mut observation = crate::support::observation();
    row.runtime = neural_stream_memory_ir_core::looped::RuntimePin::Pinned(absent);
    observation.runtime = absent;
    assert_eq!(
        admit(row, observation),
        Err(crate::support::Error::RuntimeUnpinned)
    );
}

// The all-zero commit is git's null object id and names no commit; the shell and
// these fixtures also encode a mutable reference as it. It never pins a
// revision, even when a frozen row holds the same bytes.
#[test]
fn the_null_commit_never_pins_a_revision() {
    let admit = |revision, pin| {
        let mut row = crate::support::registration();
        row.revision = revision;
        let mut observation = crate::support::observation();
        observation.revision = neural_stream_memory_ir_core::looped::RevisionPin::parse(pin);
        neural_stream_memory_ir_core::looped::admit_source(&[row], &observation)
            .map(|admission| admission.revision())
    };
    // Control: the same row and observation pinned to a real commit admit it.
    assert_eq!(
        admit(crate::support::commit(), crate::support::REVISION),
        Ok(crate::support::commit())
    );
    assert_eq!(
        admit([0; 20], "0000000000000000000000000000000000000000"),
        Err(crate::support::Error::MutableRevision)
    );
}

// Admission never depends on registry order: a member, repository and revision
// registered by two frozen rows admits nothing, whichever row comes first and
// whatever facts the rows bind.
#[test]
fn a_source_registered_twice_admits_in_neither_order() {
    let observation = crate::support::observation();
    let admit = |registry: &[neural_stream_memory_ir_core::looped::Registration]| {
        neural_stream_memory_ir_core::looped::admit_source(registry, &observation)
            .map(|admission| admission.code())
    };
    let bound = crate::support::registration();
    // Control: the bound row registered once admits.
    assert_eq!(admit(&[bound]), Ok(crate::support::id(4)));
    let mut files = bound;
    files.files = crate::support::id(9);
    let mut code = bound;
    code.code = neural_stream_memory_ir_core::looped::CodeReview::Reviewed(crate::support::id(9));
    for (case, registry) in [
        ("files differ, bound row first", [bound, files]),
        ("files differ, bound row second", [files, bound]),
        ("code differs, bound row first", [bound, code]),
        ("code differs, bound row second", [code, bound]),
        ("identical rows", [bound, bound]),
    ] {
        assert_eq!(
            admit(&registry),
            Err(crate::support::Error::UnregisteredSource),
            "{case}"
        );
    }
}

// A revision pin is exactly forty lowercase hex digits; any other byte, length or
// case leaves the reference mutable.
#[test]
fn revision_pins_require_exactly_forty_lowercase_hex_digits() {
    use neural_stream_memory_ir_core::looped::RevisionPin;

    let valid = "0123456789abcdef0123456789abcdef01234567";
    assert!(matches!(RevisionPin::parse(valid), RevisionPin::Commit(_)));

    let uppercase = "0123456789ABCDEF0123456789abcdef01234567";
    let invalid_high = "0123456789abcdefg123456789abcdef01234567";
    let invalid_low = "0123456789abcdef0123456789abcdef0g234567";
    let short = "0123456789abcdef";
    let long = "0123456789abcdef0123456789abcdef012345678";
    for text in [uppercase, invalid_high, invalid_low, short, long, ""] {
        assert_eq!(RevisionPin::parse(text), RevisionPin::Mutable);
    }
}
