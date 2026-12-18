const REPORT: &str = "../../research/current/looped_model_adapter/CAMPAIGN_REPORT.json";
/// A present report self-identity in the form the publisher writes.
const REPORT_IDENTITY: &str = "abababababababababababababababababababababababababababababababab";

type Outcome = neural_stream_memory_ir_shell::coordinator::Outcome;

struct TempDirectory(std::path::PathBuf);

impl TempDirectory {
    fn new(label: &str) -> std::io::Result<Self> {
        use std::sync::atomic::{AtomicUsize, Ordering};

        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "memory-ir-shell-{}-{}-{label}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn padded_report(size: usize) -> Vec<u8> {
    let mut bytes = format!(
        r#"{{"decision":{{"label":"not-adopted","verdict":"not-adopted","evidence_complete":true,"adapter_active":false}},"report_blake3":"{REPORT_IDENTITY}"}}"#
    )
    .into_bytes();
    assert!(bytes.len() <= size);
    bytes.resize(size, b' ');
    bytes
}

fn policy_request(
    episode: &neural_stream_memory_ir_shell::coordinator::Episode,
) -> neural_stream_memory_ir_shell::coordinator::PolicyRequest<'_> {
    neural_stream_memory_ir_shell::coordinator::PolicyRequest {
        rendered: &episode.rendered,
        views: &episode.admission.views,
        history: &episode.admission.history,
        protocol: &episode.admission.protocol,
    }
}

#[derive(Clone, Copy)]
enum ReadMismatch {
    Subject,
    Content,
    Epoch,
}

struct MismatchMemory(ReadMismatch);

impl neural_stream_memory_ir_shell::coordinator::MemoryPort for MismatchMemory {
    fn observe(
        &mut self,
        observed_at: i64,
    ) -> neural_stream_memory_ir_core::coordinator::EpochObservation {
        let fence = neural_stream_memory_ir_shell::coordinator::fixture::sample::fence();
        neural_stream_memory_ir_core::coordinator::EpochObservation {
            repository_epoch: fence.repository_epoch,
            policy_epoch: fence.policy_epoch,
            observed_at,
        }
    }

    fn read(
        &mut self,
        request: neural_stream_memory_ir_shell::coordinator::ReadRequest,
    ) -> Result<neural_stream_memory_ir_shell::coordinator::ReadObservation, &'static str> {
        let other = neural_stream_memory_ir_shell::coordinator::fixture::sample::id(99);
        Ok(
            neural_stream_memory_ir_shell::coordinator::ReadObservation {
                subject: if matches!(self.0, ReadMismatch::Subject) {
                    other
                } else {
                    request.subject
                },
                content: if matches!(self.0, ReadMismatch::Content) {
                    other
                } else {
                    request.subject
                },
                epoch: if matches!(self.0, ReadMismatch::Epoch) {
                    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(other)
                } else {
                    request.epoch
                },
            },
        )
    }
}

/// Memory adapter that reports its epoch observation at a fixed time, or at
/// the time the shell asks for when none is set.
struct ClockMemory {
    observed_at: Option<i64>,
    read_count: u32,
}

impl neural_stream_memory_ir_shell::coordinator::MemoryPort for ClockMemory {
    fn observe(
        &mut self,
        observed_at: i64,
    ) -> neural_stream_memory_ir_core::coordinator::EpochObservation {
        let fence = neural_stream_memory_ir_shell::coordinator::fixture::sample::fence();
        neural_stream_memory_ir_core::coordinator::EpochObservation {
            repository_epoch: fence.repository_epoch,
            policy_epoch: fence.policy_epoch,
            observed_at: self.observed_at.unwrap_or(observed_at),
        }
    }

    fn read(
        &mut self,
        request: neural_stream_memory_ir_shell::coordinator::ReadRequest,
    ) -> Result<neural_stream_memory_ir_shell::coordinator::ReadObservation, &'static str> {
        self.read_count += 1;
        Ok(
            neural_stream_memory_ir_shell::coordinator::ReadObservation {
                subject: request.subject,
                content: request.subject,
                epoch: request.epoch,
            },
        )
    }
}

#[test]
fn campaign_passes_every_control_and_excludes_the_not_adopted_cohort()
-> Result<(), Box<dyn std::error::Error>> {
    let campaign = neural_stream_memory_ir_shell::coordinator::fixture::evaluate(
        std::path::Path::new(REPORT),
    )?;
    let failed: Vec<_> = campaign
        .controls
        .iter()
        .filter(|control| !control.is_passed)
        .map(|control| control.name)
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
    assert!(campaign.is_all_passed);
    assert_eq!(campaign.selection.selected, Some("deterministic"));
    assert_eq!(campaign.cohort.published_decision, "not-adopted");
    assert_eq!(campaign.cohort.cohort_use, "excluded");
    assert!(!campaign.cohort.blocks_other_families);
    assert!(campaign.materialization.iter().any(|row| {
        row.case == "ouro-not-adopted" && row.outcome == "fallback:SourceNotAdmitted"
    }));
    Ok(())
}

#[test]
fn prompt_adapter_output_is_decoded_and_admitted_before_any_read()
-> Result<(), Box<dyn std::error::Error>> {
    let sample = neural_stream_memory_ir_shell::coordinator::fixture::sample::episode(
        neural_stream_memory_ir_shell::coordinator::fixture::sample::bounds(None),
        4096,
    )?;
    let recall = format!(
        "recall-experience {}",
        neural_stream_memory_ir_shell::coordinator::hex(
            neural_stream_memory_ir_shell::coordinator::fixture::sample::id(30)
        )
    );
    let completion =
        neural_stream_memory_ir_shell::coordinator::fake::Completion::new(&["commit 00", &recall]);
    let mut policy = neural_stream_memory_ir_shell::coordinator::PromptPolicy::new(completion);
    let mut memory = neural_stream_memory_ir_shell::coordinator::fake::Memory::new(
        neural_stream_memory_ir_core::coordinator::MemoryState::Valid,
    );
    let episode =
        neural_stream_memory_ir_shell::coordinator::run(&mut policy, &mut memory, sample, 4)?;
    assert_eq!(
        episode.outcomes.first(),
        Some(&Outcome::Undecodable(
            neural_stream_memory_ir_core::coordinator::DecodeError::CommitRequested
        ))
    );
    assert!(matches!(episode.outcomes.get(1), Some(Outcome::Read(_))));
    assert_eq!(episode.outcomes.len(), 2);
    assert_eq!(episode.policy_call_count, 3);
    assert_eq!(memory.read_count(), 1);
    assert_eq!(episode.charged_access_count, 3);
    assert_eq!(
        episode.admission.current_time,
        neural_stream_memory_ir_shell::coordinator::fixture::sample::START_TIME + 2
    );
    assert_eq!(
        episode.admission.remaining_access_count,
        neural_stream_memory_ir_shell::coordinator::fixture::sample::TASK_BUDGET_COUNT - 3
    );
    assert!(policy.prompt_bytes() > 0);
    Ok(())
}

// Pins identity text to the lowercase hexadecimal that hex writes: uppercase
// digits and a sign that integer parsing accepts are refused. A model
// completion that names its subject that way decodes to no subject and reads
// nothing.
#[test]
fn identity_text_parses_only_lowercase_hexadecimal() -> Result<(), Box<dyn std::error::Error>> {
    use neural_stream_memory_ir_shell::coordinator::fixture::sample;
    use neural_stream_memory_ir_shell::coordinator::{hex, parse_hex};

    let identity = sample::id(0xab);
    let lower = hex(identity);
    assert_eq!(parse_hex(&lower), Some(identity));
    for text in [
        lower.to_uppercase(),
        format!("A{}", &lower[1..]),
        "+b".repeat(32),
        "0g".repeat(32),
    ] {
        assert_eq!(parse_hex(&text), None, "{text}");
    }

    let subject = hex(sample::id(30));
    let read = Outcome::Read(
        neural_stream_memory_ir_shell::coordinator::ReadObservation {
            subject: sample::id(30),
            content: sample::id(30),
            epoch: sample::epoch(),
        },
    );
    let undecodable = Outcome::Undecodable(
        neural_stream_memory_ir_core::coordinator::DecodeError::MissingSubject,
    );
    for (named, expected) in [
        (subject.clone(), read),
        (subject.to_uppercase(), undecodable),
        ("+e".repeat(32), undecodable),
    ] {
        let reply = format!("recall-experience {named}");
        let completion =
            neural_stream_memory_ir_shell::coordinator::fake::Completion::new(&[&reply]);
        let mut policy = neural_stream_memory_ir_shell::coordinator::PromptPolicy::new(completion);
        let mut memory = neural_stream_memory_ir_shell::coordinator::fake::Memory::new(
            neural_stream_memory_ir_core::coordinator::MemoryState::Valid,
        );
        let episode = neural_stream_memory_ir_shell::coordinator::run(
            &mut policy,
            &mut memory,
            sample::episode(sample::bounds(None), 4096)?,
            1,
        )?;
        assert_eq!(episode.outcomes, [expected], "{reply}");
        assert_eq!(memory.read_count(), u32::from(expected == read));
    }
    Ok(())
}

#[test]
fn published_decision_must_be_consistent_and_known() {
    let decode = neural_stream_memory_ir_shell::coordinator::decode_report;
    let report = |label: &str, verdict: &str, evidence_complete: bool, adapter_active: bool| {
        format!(
            r#"{{"campaign":{{"decision":"blocked:evaluation-incomplete"}},"decision":{{"label":"{label}","verdict":"{verdict}","evidence_complete":{evidence_complete},"adapter_active":{adapter_active}}},"report_blake3":"{REPORT_IDENTITY}"}}"#
        )
    };
    let not_adopted = decode(report("not-adopted", "not-adopted", true, false).as_bytes());
    assert!(not_adopted.is_ok_and(|published| {
        published.label == "not-adopted"
            && published.decision == neural_stream_memory_ir_core::looped::Decision::NotAdopted
    }));
    let blocked = decode(report("blocked:source-not-admitted", "blocked", false, false).as_bytes());
    assert!(blocked.is_ok_and(|decision| decision.decision
        == neural_stream_memory_ir_core::looped::Decision::Blocked(
            neural_stream_memory_ir_core::looped::BlockReason::SourceNotAdmitted
        )));
    assert!(decode(report("not-adopted", "not", true, false).as_bytes()).is_err());
    assert!(decode(report("not-adopted", "admitted", true, false).as_bytes()).is_err());
    assert!(decode(report("not-adopted", "not-adopted", false, false).as_bytes()).is_err());
    assert!(decode(report("not-adopted", "not-adopted", true, true).as_bytes()).is_err());
    assert!(decode(report("admitted", "admitted", false, true).as_bytes()).is_err());
    assert!(decode(report("admitted", "admitted", true, false).as_bytes()).is_err());
    assert!(
        decode(report("blocked:source-not-admitted", "block", false, false).as_bytes()).is_err()
    );
    assert!(
        decode(
            report(
                "blocked:evaluation-incomplete",
                "blocked:source-not-admitted",
                false,
                false,
            )
            .as_bytes(),
        )
        .is_err()
    );
    assert!(decode(report("blocked:anything", "blocked", false, false).as_bytes()).is_err());
    assert!(decode(report("adopted-anyway", "adopted-anyway", true, false).as_bytes()).is_err());
    assert!(decode(
        format!(r#"{{"campaign":{{"decision":"not-adopted"}},"decision":{{"verdict":"not-adopted","evidence_complete":true,"adapter_active":false}},"report_blake3":"{REPORT_IDENTITY}"}}"#).as_bytes()
    )
    .is_err());
}

fn not_adopted_report(identity: &str) -> String {
    format!(
        r#"{{"decision":{{"label":"not-adopted","verdict":"not-adopted","evidence_complete":true,"adapter_active":false}},"report_blake3":"{identity}"}}"#
    )
}

// Pins the publisher's self-identity, which the campaign copies into its
// cohort row, to 64 lowercase hexadecimal digits naming a present identity;
// a report naming any other is refused, and so is the campaign over it.
#[test]
fn published_report_identity_must_be_a_present_lowercase_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let decode = neural_stream_memory_ir_shell::coordinator::decode_report;
    let invalid =
        neural_stream_memory_ir_shell::coordinator::Error::Decision("report identity invalid");
    assert_eq!(
        decode(not_adopted_report(REPORT_IDENTITY).as_bytes())?.report_blake3,
        REPORT_IDENTITY
    );
    let zero = "0".repeat(64);
    for identity in [
        String::new(),
        "ab".to_owned(),
        REPORT_IDENTITY[1..].to_owned(),
        format!("{REPORT_IDENTITY}ab"),
        zero.clone(),
        format!("b3:{zero}"),
        REPORT_IDENTITY.to_uppercase(),
        "not-an-identity".to_owned(),
    ] {
        assert_eq!(
            decode(not_adopted_report(&identity).as_bytes()),
            Err(invalid),
            "{identity}"
        );
    }

    let directory = TempDirectory::new("report-identity")?;
    let report = std::fs::read_to_string(REPORT)?;
    let published = decode(report.as_bytes())?.report_blake3;
    assert_eq!(report.matches(published.as_str()).count(), 1);
    for identity in [String::new(), zero] {
        let path = directory.path().join("report.json");
        std::fs::write(&path, report.replacen(&published, &identity, 1))?;
        assert_eq!(
            neural_stream_memory_ir_shell::coordinator::fixture::evaluate(&path)
                .map(|campaign| campaign.is_all_passed),
            Err(invalid),
            "{identity}"
        );
    }
    Ok(())
}

// Pins refusal of a report that repeats a top-level key, where a JSON value
// keeps the last one: a repeated decision, a repeated identity, and a
// repeated key the decoder does not read. The whole document must still be
// JSON, a value the decoder does not read included, and a report that is
// valid JSON but not an object names no decision, as before, even one whose
// elements could stand for the fields by position.
#[test]
fn published_report_refuses_a_repeated_top_level_key() {
    let decode = neural_stream_memory_ir_shell::coordinator::decode_report;
    let error = neural_stream_memory_ir_shell::coordinator::Error::Decision;
    let decision = r#"{"label":"not-adopted","verdict":"not-adopted","evidence_complete":true,"adapter_active":false}"#;
    let blocked =
        r#"{"label":"blocked:runtime-unavailable","verdict":"blocked","adapter_active":false}"#;
    let other = "cd".repeat(32);
    let control =
        format!(r#"{{"campaign":{{}},"decision":{decision},"report_blake3":"{REPORT_IDENTITY}"}}"#);
    assert_eq!(
        decode(control.as_bytes()).map(|published| published.label),
        Ok("not-adopted".to_owned())
    );
    for report in [
        format!(
            r#"{{"decision":{decision},"decision":{blocked},"report_blake3":"{REPORT_IDENTITY}"}}"#
        ),
        format!(
            r#"{{"decision":{decision},"report_blake3":"{REPORT_IDENTITY}","report_blake3":"{other}"}}"#
        ),
        format!(
            r#"{{"campaign":{{}},"decision":{decision},"campaign":{{}},"report_blake3":"{REPORT_IDENTITY}"}}"#
        ),
    ] {
        assert_eq!(
            decode(report.as_bytes()),
            Err(error("report key repeated")),
            "{report}"
        );
    }
    assert_eq!(
        decode(format!(r#"[{decision},"{REPORT_IDENTITY}"]"#).as_bytes()),
        Err(error("published decision missing"))
    );
    assert_eq!(decode(b"[]"), Err(error("published decision missing")));
    let with_campaign = |campaign: &[u8]| {
        [
            br#"{"campaign":"#.as_slice(),
            campaign,
            br#","decision":"#,
            decision.as_bytes(),
            br#","report_blake3":""#,
            REPORT_IDENTITY.as_bytes(),
            br#""}"#,
        ]
        .concat()
    };
    for report in [
        b"{".to_vec(),
        b"[".to_vec(),
        b"[}".to_vec(),
        b"[\"\xff\"]".to_vec(),
        with_campaign(b"\"\xff\""),
        with_campaign(br#""\ud800""#),
        with_campaign(b"1e400"),
    ] {
        assert_eq!(
            decode(&report),
            Err(error("report not JSON")),
            "{}",
            String::from_utf8_lossy(&report)
        );
    }
}

// Pins call accounting and descending-weight selection in each policy adapter.
#[test]
fn policy_adapters_count_calls_and_model_policy_ranks_weights()
-> Result<(), Box<dyn std::error::Error>> {
    let episode = neural_stream_memory_ir_shell::coordinator::fixture::sample::episode(
        neural_stream_memory_ir_shell::coordinator::fixture::sample::bounds(None),
        4096,
    )?;
    let request = policy_request(&episode);

    let mut deterministic = neural_stream_memory_ir_shell::coordinator::DeterministicPolicy::new(
        Vec::new(),
        neural_stream_memory_ir_shell::coordinator::fixture::sample::id(60),
    );
    assert_eq!(
        neural_stream_memory_ir_shell::coordinator::PolicyPort::propose(
            &mut deterministic,
            &request,
        ),
        Ok(None)
    );
    assert_eq!(deterministic.call_count(), 1);

    let completion = neural_stream_memory_ir_shell::coordinator::fake::Completion::new(&[]);
    let mut prompted = neural_stream_memory_ir_shell::coordinator::PromptPolicy::new(completion);
    assert_eq!(
        neural_stream_memory_ir_shell::coordinator::PolicyPort::propose(&mut prompted, &request),
        Ok(None)
    );
    assert_eq!(prompted.call_count(), 1);

    let mut model = neural_stream_memory_ir_shell::coordinator::ModelPolicy::new(
        [1, 4, 3, 2],
        neural_stream_memory_ir_shell::coordinator::fixture::sample::id(60),
    );
    let proposal =
        neural_stream_memory_ir_shell::coordinator::PolicyPort::propose(&mut model, &request)
            .expect("model adapter must return a proposal");
    assert_eq!(model.call_count(), 1);
    assert_eq!(
        proposal.map(|draft| draft.operation_name),
        Some("propose-progress-update".to_string())
    );
    Ok(())
}

// Pins action-kind and subject filtering as separate untried-history facts.
#[test]
fn untried_subject_requires_matching_kind_and_subject() -> Result<(), Box<dyn std::error::Error>> {
    use neural_stream_memory_ir_contracts_core::ContentIdentity;
    use neural_stream_memory_ir_core::coordinator::{ActionKind, HistoryEntry, Proposal};

    let mut different_kind = neural_stream_memory_ir_shell::coordinator::fixture::sample::episode(
        neural_stream_memory_ir_shell::coordinator::fixture::sample::bounds(None),
        4096,
    )?;
    different_kind.admission.history.push(HistoryEntry {
        proposal: Proposal {
            kind: ActionKind::RecallExperience,
            subject: neural_stream_memory_ir_shell::coordinator::fixture::sample::id(10),
            protocol: different_kind.admission.protocol.identity,
        },
        is_admitted: true,
    });
    let request = policy_request(&different_kind);
    assert_eq!(
        neural_stream_memory_ir_shell::coordinator::untried(
            &request,
            ActionKind::InspectBelief,
            neural_stream_memory_ir_shell::coordinator::fixture::sample::id(60),
        ),
        Some(ContentIdentity::from_digest([10; 32]))
    );

    let mut different_subject =
        neural_stream_memory_ir_shell::coordinator::fixture::sample::episode(
            neural_stream_memory_ir_shell::coordinator::fixture::sample::bounds(None),
            4096,
        )?;
    different_subject.admission.history.push(HistoryEntry {
        proposal: Proposal {
            kind: ActionKind::InspectBelief,
            subject: neural_stream_memory_ir_shell::coordinator::fixture::sample::id(11),
            protocol: different_subject.admission.protocol.identity,
        },
        is_admitted: true,
    });
    let request = policy_request(&different_subject);
    assert_eq!(
        neural_stream_memory_ir_shell::coordinator::untried(
            &request,
            ActionKind::InspectBelief,
            neural_stream_memory_ir_shell::coordinator::fixture::sample::id(60),
        ),
        Some(ContentIdentity::from_digest([10; 32]))
    );
    Ok(())
}

// Pins run on a resumed episode: its bounds count this run's steps, reads and
// outcomes, not the ones the episode arrived with.
#[test]
fn run_bounds_only_its_own_steps_on_a_resumed_episode() -> Result<(), Box<dyn std::error::Error>> {
    use neural_stream_memory_ir_core::coordinator::{ActionKind, MemoryState};
    use neural_stream_memory_ir_shell::coordinator::fake::{Drafts, Memory};
    use neural_stream_memory_ir_shell::coordinator::fixture::sample;

    let mut episode = sample::episode(sample::bounds(None), 4096)?;
    let draft = neural_stream_memory_ir_shell::coordinator::draft(
        &episode.admission.protocol,
        ActionKind::InspectBelief,
        sample::id(10),
    );
    let mut memory = Memory::new(MemoryState::Valid);
    let first = neural_stream_memory_ir_shell::coordinator::step(
        &mut Drafts::new(vec![draft]),
        &mut memory,
        &mut episode,
    )?;
    assert!(matches!(first, Outcome::Read(_)));

    let resumed = neural_stream_memory_ir_shell::coordinator::run(
        &mut Drafts::new(Vec::new()),
        &mut memory,
        episode.clone(),
        1,
    )?;
    assert_eq!(resumed.policy_call_count, 2);
    assert_eq!(resumed.outcomes, [first]);
    assert_eq!(resumed.reads, episode.reads);

    let mut trimmed = sample::episode(sample::bounds(None), 4096)?;
    trimmed.reads.clone_from(&episode.reads);
    let resumed = neural_stream_memory_ir_shell::coordinator::run(
        &mut Drafts::new(Vec::new()),
        &mut memory,
        trimmed,
        1,
    )?;
    assert_eq!(resumed.policy_call_count, 1);
    assert!(resumed.outcomes.is_empty());
    assert_eq!(resumed.reads, episode.reads);
    Ok(())
}

// Pins a Belief view past MAX_VIEW_ITEMS: the deterministic policy still
// proposes the first untried entry, and admission refuses the oversized view
// before any read. A view at the bound is still read.
#[test]
fn oversized_view_is_refused_by_admission() -> Result<(), Box<dyn std::error::Error>> {
    use neural_stream_memory_ir_core::coordinator::{ACTION_KINDS, ActionKind, MemoryState};
    use neural_stream_memory_ir_shell::coordinator::fixture::sample;

    let bound = usize::from(neural_stream_memory_ir_core::coordinator::MAX_VIEW_ITEMS);
    for (count, expected_read) in [(bound, true), (bound + 1, false)] {
        let mut episode = sample::episode(sample::bounds(None), 4096)?;
        let entry = episode.admission.views.belief[0].clone();
        let subject = entry.content_identity;
        episode.admission.views.belief = vec![entry; count];
        assert_eq!(
            neural_stream_memory_ir_shell::coordinator::untried(
                &policy_request(&episode),
                ActionKind::InspectBelief,
                sample::id(60),
            ),
            Some(subject)
        );
        let mut policy = neural_stream_memory_ir_shell::coordinator::DeterministicPolicy::new(
            ACTION_KINDS.to_vec(),
            sample::id(60),
        );
        let mut memory =
            neural_stream_memory_ir_shell::coordinator::fake::Memory::new(MemoryState::Valid);
        let outcome = neural_stream_memory_ir_shell::coordinator::step(
            &mut policy,
            &mut memory,
            &mut episode,
        )?;
        let expected = if expected_read {
            Outcome::Read(
                neural_stream_memory_ir_shell::coordinator::ReadObservation {
                    subject,
                    content: subject,
                    epoch: sample::epoch(),
                },
            )
        } else {
            Outcome::Denied(neural_stream_memory_ir_core::coordinator::Denial::Malformed)
        };
        assert_eq!(outcome, expected, "{count} entries");
        assert_eq!(memory.read_count(), u32::from(expected_read));
    }
    Ok(())
}

// Pins accepted exact render capacity, byte accounting, and the empty zero bound.
#[test]
fn render_enforces_exact_byte_bounds_and_counts_emitted_bytes()
-> Result<(), Box<dyn std::error::Error>> {
    let episode = neural_stream_memory_ir_shell::coordinator::fixture::sample::episode(
        neural_stream_memory_ir_shell::coordinator::fixture::sample::bounds(None),
        4096,
    )?;
    let views = &episode.admission.views;
    let lines = neural_stream_memory_ir_shell::coordinator::view_lines(views);

    let at_boundary = format!("{}\n", lines[0]);
    let rendered = neural_stream_memory_ir_shell::coordinator::render(
        views,
        u64::try_from(at_boundary.len())?,
    )?;
    assert_eq!(rendered.text, at_boundary);
    assert_eq!(rendered.byte_count, u64::try_from(at_boundary.len())?);
    assert!(rendered.is_truncated);

    let empty = neural_stream_memory_ir_shell::coordinator::render(views, 0)?;
    assert_eq!(empty.text, "");
    assert_eq!(empty.byte_count, 0);
    assert!(empty.is_truncated);

    let complete = neural_stream_memory_ir_shell::coordinator::render(views, 4096)?;
    assert_eq!(complete.byte_count, u64::try_from(complete.text.len())?);
    Ok(())
}

// Pins verified/candidate standing and complete/pending progress rendering.
#[test]
fn view_lines_render_typed_standing_and_completion() -> Result<(), Box<dyn std::error::Error>> {
    let mut episode = neural_stream_memory_ir_shell::coordinator::fixture::sample::episode(
        neural_stream_memory_ir_shell::coordinator::fixture::sample::bounds(None),
        4096,
    )?;
    episode.admission.views.belief[0].standing =
        neural_stream_memory_ir_core::coordinator::Standing::Verified;
    episode.admission.views.belief[1].standing =
        neural_stream_memory_ir_core::coordinator::Standing::Candidate;
    episode.admission.views.progress[0].complete = true;
    let lines = neural_stream_memory_ir_shell::coordinator::view_lines(&episode.admission.views);
    assert!(lines[0].contains(" verified "));
    assert!(lines[1].contains(" candidate "));
    assert!(lines[2].ends_with(" complete"));
    Ok(())
}

// Pins refusal of reads whose subject, bytes, or repository epoch do not bind.
#[test]
fn corrupt_read_requires_subject_content_and_epoch_binding()
-> Result<(), Box<dyn std::error::Error>> {
    use neural_stream_memory_ir_core::coordinator::ActionKind;

    for mismatch in [
        ReadMismatch::Subject,
        ReadMismatch::Content,
        ReadMismatch::Epoch,
    ] {
        let mut episode = neural_stream_memory_ir_shell::coordinator::fixture::sample::episode(
            neural_stream_memory_ir_shell::coordinator::fixture::sample::bounds(None),
            4096,
        )?;
        let draft = neural_stream_memory_ir_shell::coordinator::draft(
            &episode.admission.protocol,
            ActionKind::InspectBelief,
            neural_stream_memory_ir_shell::coordinator::fixture::sample::id(10),
        );
        let mut policy = neural_stream_memory_ir_shell::coordinator::fake::Drafts::new(vec![draft]);
        let mut memory = MismatchMemory(mismatch);
        let outcome = neural_stream_memory_ir_shell::coordinator::step(
            &mut policy,
            &mut memory,
            &mut episode,
        )?;
        assert_eq!(outcome, Outcome::CorruptRead);
        assert!(episode.reads.is_empty());
    }
    Ok(())
}

// Pins the read fence to the shell's step time: an epoch observation the
// adapter reports at another time is denied as outside the batch, even when
// that time lies inside the window, and no read runs.
#[test]
fn epoch_fence_checks_the_shell_time_not_the_adapter_time() -> Result<(), Box<dyn std::error::Error>>
{
    use neural_stream_memory_ir_core::coordinator::{ActionKind, EpochError};
    use neural_stream_memory_ir_shell::coordinator::fixture::sample;

    let read = Outcome::Read(
        neural_stream_memory_ir_shell::coordinator::ReadObservation {
            subject: sample::id(10),
            content: sample::id(10),
            epoch: sample::epoch(),
        },
    );
    let outside = Outcome::EpochDenied(EpochError::OutsideBatch);
    let past_boundary = sample::BOUNDARY_TIME + 5;
    for (now, adapter_time, expected) in [
        (past_boundary, Some(50), outside),
        (sample::START_TIME, Some(sample::START_TIME + 1), outside),
        (sample::START_TIME, Some(sample::START_TIME - 1), outside),
        (past_boundary, None, outside),
        (sample::START_TIME, None, read),
    ] {
        let mut episode = sample::episode(sample::bounds(None), 4096)?;
        episode.admission.current_time = now;
        episode.admission.authority.valid_until = 1_000;
        let draft = neural_stream_memory_ir_shell::coordinator::draft(
            &episode.admission.protocol,
            ActionKind::InspectBelief,
            sample::id(10),
        );
        let mut policy = neural_stream_memory_ir_shell::coordinator::fake::Drafts::new(vec![draft]);
        let mut memory = ClockMemory {
            observed_at: adapter_time,
            read_count: 0,
        };
        let outcome = neural_stream_memory_ir_shell::coordinator::step(
            &mut policy,
            &mut memory,
            &mut episode,
        )?;
        assert_eq!(
            outcome, expected,
            "shell time {now}, adapter time {adapter_time:?}"
        );
        let read_count = u32::from(expected == read);
        assert_eq!(memory.read_count, read_count);
        assert_eq!(episode.reads.len(), usize::try_from(read_count)?);
    }
    Ok(())
}

// Pins inclusive maximum report size and propagation of actual read failures.
#[test]
fn published_report_read_is_bounded_and_propagates_io_errors()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = TempDirectory::new("published-report-boundary")?;
    let decode = neural_stream_memory_ir_shell::coordinator::read_published;
    let error = neural_stream_memory_ir_shell::coordinator::Error::Decision;
    assert_eq!(decode(directory.path()), Err(error("report unreadable")));

    let report_path = directory.path().join("report.json");
    let maximum = usize::try_from(neural_stream_memory_ir_shell::coordinator::MAX_REPORT_BYTES)?;
    std::fs::write(&report_path, padded_report(maximum + 1))?;
    assert_eq!(decode(&report_path), Err(error("report too large")));

    std::fs::write(&report_path, padded_report(maximum))?;
    let published = decode(&report_path)?;
    assert_eq!(published.label, "not-adopted");
    assert_eq!(
        published.decision,
        neural_stream_memory_ir_core::looped::Decision::NotAdopted
    );
    Ok(())
}

// A report path names a regular file: a FIFO is refused at once rather than
// waiting for a writer, and a device is refused before any byte is read.
#[test]
fn published_report_path_must_be_a_regular_file() -> Result<(), Box<dyn std::error::Error>> {
    let directory = TempDirectory::new("published-report-file-type")?;
    let error = neural_stream_memory_ir_shell::coordinator::Error::Decision;
    let fifo = directory.path().join("report.fifo");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        0,
    )?;
    for path in [fifo, std::path::PathBuf::from("/dev/zero")] {
        let (sender, receiver) = std::sync::mpsc::channel();
        let reader = path.clone();
        let _reading = std::thread::spawn(move || {
            let _sent = sender.send(neural_stream_memory_ir_shell::coordinator::read_published(
                &reader,
            ));
        });
        let result = receiver.recv_timeout(std::time::Duration::from_secs(10));
        assert_eq!(result, Ok(Err(error("report unreadable"))), "{path:?}");
    }
    Ok(())
}
