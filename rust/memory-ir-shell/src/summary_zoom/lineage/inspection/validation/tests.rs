use super::super::super::model::Error;
use neural_stream_memory_ir_contracts_core::{ArtifactId, ContentIdentity};
use neural_stream_memory_ir_core::summary_zoom::{Candidate, RawLeaf};
use neural_stream_memory_ir_query_core::query::{Binding, Exclusion, ExclusionReason, Page};
use neural_stream_memory_ir_store_core::store::EpochIdentity;

const fn identity(value: u8) -> ContentIdentity {
    ContentIdentity::from_digest([value; 32])
}

fn candidate(with_inputs: bool) -> Candidate {
    let child = identity(2);
    let source = identity(3);
    let generation =
        with_inputs.then(
            || neural_stream_memory_ir_core::summary_zoom::generation::Record {
                repository_parent: EpochIdentity::from_content(identity(1)),
                input_manifest: identity(4),
                input_manifest_bytes: vec![1],
                input_children: vec![
                    neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
                        artifact: "source-a".to_string(),
                        leaf: 0,
                        recorded_minute: 10,
                        valid_minute: 10,
                    },
                ],
                raw_order: vec![0],
                raw_artifacts: vec!["source-a".to_string()],
                template_identity: identity(5),
                template: neural_stream_memory_ir_core::summary_zoom::generation::Template {
                    framing:
                        neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
                    prefix: Vec::new(),
                    separator: Vec::new(),
                    suffix: Vec::new(),
                },
                input_identity: identity(6),
                rendered_input: vec![1],
                model_revision: identity(7),
                decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
                    max_output_tokens: 1,
                    temperature_ppm: 0,
                    top_p_ppm: 1_000_000,
                    top_k: 0,
                    seed: 1,
                },
                output_identity: identity(8),
                output: vec![1],
            },
        );
    Candidate {
        epoch: EpochIdentity::from_content(identity(1)),
        content: identity(9),
        manifest: identity(10),
        children: vec![child],
        leaves: vec![RawLeaf {
            child,
            source,
            start_bytes: 0,
            end_bytes: 1,
            chronology: 10,
        }],
        from: 10,
        until: 10,
        compiler_version: identity(11),
        compiler_config: identity(12),
        policy: identity(13),
        authority: identity(14),
        tests: vec![identity(15)],
        known_loss: "details compressed".to_string(),
        uncertainty: "source truth remains unverified".to_string(),
        generation,
    }
}

fn page(reason: ExclusionReason) -> Page {
    let artifact_id = ArtifactId::parse("excluded-source").expect("artifact");
    Page {
        binding: Binding {
            epoch: EpochIdentity::from_content(identity(1)),
            policy_identity: identity(2),
            filters_identity: identity(3),
            ordering_identity: identity(4),
            boundary_content_identity: None,
            boundary_artifact_id: None,
        },
        records: Vec::new(),
        exclusions: vec![Exclusion {
            artifact_id,
            reason,
        }],
        eligible_items: 0,
        truncated: false,
        complete: true,
        continuation: None,
    }
}

fn error_name(result: Result<(), Error>) -> String {
    format!("{:?}", result.expect_err("validation must reject"))
}

// Pins that an excluded unrelated family is permitted for bound generated reads.
#[test]
fn generated_page_family_exclusion_is_allowed() {
    assert_eq!(
        super::allow_generated_page(&candidate(true), &page(ExclusionReason::Family),)
            .map_err(|error| format!("{error:?}")),
        Ok(())
    );
}

// Pins that an unsupported page exclusion is rejected for bound generation.
#[test]
fn generated_page_scope_exclusion_is_unavailable() {
    assert_eq!(
        error_name(super::allow_generated_page(
            &candidate(true),
            &page(ExclusionReason::Scope),
        )),
        "Unavailable"
    );
}

// Pins that page exclusions do not matter to legacy unbound generation.
#[test]
fn legacy_page_scope_exclusion_remains_allowed() {
    assert_eq!(
        super::allow_generated_page(&candidate(false), &page(ExclusionReason::Scope),)
            .map_err(|error| format!("{error:?}")),
        Ok(())
    );
}

// Pins the time exclusion exception independently from the family exception.
#[test]
fn generated_page_time_exclusion_is_allowed() {
    assert_eq!(
        super::allow_generated_page(&candidate(true), &page(ExclusionReason::Time),)
            .map_err(|error| format!("{error:?}")),
        Ok(())
    );
}

// Pins exact expected-child binding before any subset validation.
#[test]
fn expected_child_leaf_mismatch_returns_binding() {
    let candidate = candidate(false);
    let expected_leaves = [];
    let expected_records = [];
    let expected = super::super::ExpectedChild {
        leaves: &expected_leaves,
        records: &expected_records,
        spans: None,
    };
    assert_eq!(
        error_name(super::candidate(
            &candidate,
            &page(ExclusionReason::Family),
            &[],
            Some(expected),
            false,
        )),
        "Binding"
    );
}
