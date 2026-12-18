#[path = "generation/accounting.rs"]
mod accounting;

// r[verify summary_zoom.generation.model_requests_an_additional_source]
#[test]
fn ordered_render_uses_only_declared_child_bytes_and_fails_before_oversize(
) -> Result<(), neural_stream_memory_ir_core::summary_zoom::generation::Error> {
    let template = neural_stream_memory_ir_core::summary_zoom::generation::Template {
        framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::LengthPrefixed,
        prefix: b"[".to_vec(),
        separator: b"|".to_vec(),
        suffix: b"]".to_vec(),
    };
    let first = neural_stream_memory_ir_core::summary_zoom::generation::render(
        &template,
        &[b"alpha", b"beta"],
    )?;
    let second = neural_stream_memory_ir_core::summary_zoom::generation::render(
        &template,
        &[b"alpha", b"beta"],
    )?;
    assert_eq!(first, second);
    assert_eq!(
        first,
        [
            b"[".as_slice(),
            &5_u64.to_le_bytes(),
            b"alpha",
            b"|",
            &4_u64.to_le_bytes(),
            b"beta",
            b"]"
        ]
        .concat()
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::generation::render(&template, &[]),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Bounds)
    );
    let exact_child =
        vec![0; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES - 10];
    let exact = neural_stream_memory_ir_core::summary_zoom::generation::render(
        &template,
        &[exact_child.as_slice()],
    )?;
    assert_eq!(
        exact.len(),
        neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::generation::bounded_length(
            &template,
            &[u64::try_from(exact_child.len()).map_err(|_| {
                neural_stream_memory_ir_core::summary_zoom::generation::Error::Bounds
            })?],
        ),
        Ok(
            u32::try_from(neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES)
                .map_err(|_| {
                    neural_stream_memory_ir_core::summary_zoom::generation::Error::Bounds
                })?
        ),
    );
    let zero_child: &[u8] = &[];
    let sixty_four: Vec<&[u8]> = vec![zero_child; 64];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::generation::render(&template, &sixty_four)
            .map(|bytes| bytes.len()),
        Ok(64 * 8 + 63 + 2)
    );
    let sixty_five: Vec<&[u8]> = vec![zero_child; 65];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::generation::render(&template, &sixty_five),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Bounds)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::generation::render(
            &template,
            &[&vec![0; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES]],
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Bounds)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::generation::bounded_length(
            &template,
            &[
                u64::try_from(neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES)
                    .map_err(|_| {
                        neural_stream_memory_ir_core::summary_zoom::generation::Error::Bounds
                    })?
            ]
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Bounds)
    );
    Ok(())
}

#[test]
fn verbatim_prompt_preserves_exact_ascii_child_lines(
) -> Result<(), neural_stream_memory_ir_core::summary_zoom::generation::ascii::Error> {
    let source = neural_stream_memory_ir_core::summary_zoom::generation::ascii::source_line(
        neural_stream_memory_ir_core::summary_zoom::generation::ascii::SourceLine {
            id: "dev-s0",
            recorded_minute: 0,
            valid_minute: 0,
            bytes: "a \"quote\", café 😀\n".as_bytes(),
        },
    )?;
    assert_eq!(
        source,
        b"dev-s0 recorded=0 valid=0 bytes=\"a \\\"quote\\\", caf\\u00e9 \\ud83d\\ude00\\n\"\n"
    );
    let summary = neural_stream_memory_ir_core::summary_zoom::generation::ascii::admitted_line(
        neural_stream_memory_ir_core::summary_zoom::generation::ascii::AdmittedLine {
            id: "node-1",
            children: &["dev-s0", "dev-s1"],
            bytes: b"{\"facts\":[]}",
        },
    )?;
    assert_eq!(
        summary,
        b"node-1 children=dev-s0,dev-s1 bytes=\"{\\\"facts\\\":[]}\"\n"
    );
    let template = neural_stream_memory_ir_core::summary_zoom::generation::Template {
        framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
        prefix: b"BOUND_CHILDREN\n".to_vec(),
        separator: Vec::new(),
        suffix: b"END_BOUND_CHILDREN\n".to_vec(),
    };
    let prompt = neural_stream_memory_ir_core::summary_zoom::generation::render(
        &template,
        &[&source, &summary],
    )
    .map_err(|_| neural_stream_memory_ir_core::summary_zoom::generation::ascii::Error::Bounds)?;
    assert_eq!(
        prompt,
        [
            b"BOUND_CHILDREN\n".as_slice(),
            source.as_slice(),
            summary.as_slice(),
            b"END_BOUND_CHILDREN\n",
        ]
        .concat()
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::generation::ascii::source_line(
            neural_stream_memory_ir_core::summary_zoom::generation::ascii::SourceLine {
                id: "dev s0",
                recorded_minute: 0,
                valid_minute: 0,
                bytes: b"x",
            }
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::ascii::Error::Identity)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::generation::ascii::admitted_line(
            neural_stream_memory_ir_core::summary_zoom::generation::ascii::AdmittedLine {
                id: "node-1",
                children: &["dev-s0"],
                bytes: &[0xff],
            }
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::ascii::Error::Encoding)
    );
    use neural_stream_memory_ir_core::summary_zoom::generation::ascii::{
        self, AdmittedLine, Error, SourceLine,
    };
    for (id, children) in [
        ("bad id", &["child"][..]),
        ("node", &[][..]),
        ("node", &["bad child"][..]),
    ] {
        assert_eq!(
            ascii::admitted_line(AdmittedLine {
                id,
                children,
                bytes: b"x",
            }),
            Err(Error::Identity)
        );
    }
    assert_eq!(
        ascii::source_line(SourceLine {
            id: "",
            recorded_minute: 0,
            valid_minute: 0,
            bytes: b"x",
        }),
        Err(Error::Identity)
    );
    let payload =
        vec![b'x'; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES - 22];
    let exact_summary = ascii::admitted_line(AdmittedLine {
        id: "n",
        children: &["c"],
        bytes: &payload,
    })?;
    assert_eq!(
        exact_summary.len(),
        neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    );
    Ok(())
}

// An admitted line names each child once and never its own node: a repeated
// child identifier, adjacent or not, or the node's own identifier among its
// children cannot be serialized unambiguously. Distinct children serialize
// in their given order.
#[test]
fn ascii_admitted_line_refuses_repeated_child_identifiers() {
    use neural_stream_memory_ir_core::summary_zoom::generation::ascii::{
        self, AdmittedLine, Error,
    };

    let line = |children: &[&str]| {
        ascii::admitted_line(AdmittedLine {
            id: "node-x",
            children,
            bytes: b"text",
        })
    };
    assert_eq!(
        line(&["child-b", "child-a", "child-c"]),
        Ok(b"node-x children=child-b,child-a,child-c bytes=\"text\"\n".to_vec())
    );
    for children in [
        &["child-a", "child-a"][..],
        &["child-a", "child-b", "child-a"][..],
        &["child-a", "child-b", "child-b"][..],
        // The node itself as its only, first or last child.
        &["node-x"][..],
        &["node-x", "child-a"][..],
        &["child-a", "node-x"][..],
    ] {
        assert_eq!(line(children), Err(Error::Identity));
    }
}

// ASCII chronology preserves negative timestamps, and the public serializer
// refuses an input whose exact serialized line would exceed the byte cap.
#[test]
fn ascii_generation_keeps_negative_minutes_and_enforces_output_budget() {
    use neural_stream_memory_ir_core::summary_zoom::generation::ascii::{self, SourceLine};
    assert_eq!(
        ascii::source_line(SourceLine {
            id: "source",
            recorded_minute: -7,
            valid_minute: 0,
            bytes: b"x",
        }),
        Ok(b"source recorded=-7 valid=0 bytes=\"x\"\n".to_vec())
    );

    let exact = vec![b'x'; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES - 35];
    let exact_line = ascii::source_line(SourceLine {
        id: "source",
        recorded_minute: 0,
        valid_minute: 0,
        bytes: &exact,
    })
    .expect("a line exactly at the public byte cap is accepted");
    assert_eq!(
        exact_line.len(),
        neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
    );

    let too_large = vec![
        b'x';
        neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES
            - "source".len()
    ];
    assert_eq!(
        ascii::source_line(SourceLine {
            id: "source",
            recorded_minute: 0,
            valid_minute: 0,
            bytes: &too_large,
        }),
        Err(ascii::Error::Bounds)
    );
}

// ASCII identifiers preserve both permitted repository separators verbatim.
#[test]
fn ascii_source_ids_accept_underscores_and_slashes() {
    use neural_stream_memory_ir_core::summary_zoom::generation::ascii::{self, SourceLine};

    for (id, expected) in [
        (
            "source_one",
            b"source_one recorded=0 valid=0 bytes=\"x\"\n".as_slice(),
        ),
        (
            "source/two",
            b"source/two recorded=0 valid=0 bytes=\"x\"\n".as_slice(),
        ),
    ] {
        assert_eq!(
            ascii::source_line(SourceLine {
                id,
                recorded_minute: 0,
                valid_minute: 0,
                bytes: b"x",
            }),
            Ok(expected.to_vec())
        );
    }
}

#[test]
fn three_leaf_evaluation_plan_has_a_single_pairing_level() {
    let plan = neural_stream_memory_ir_core::summary_zoom::evaluation::plan(3)
        .expect("three leaves are within the public plan bound");
    assert_eq!(plan.levels.len(), 2);
    assert_eq!(plan.levels[0].len(), 1);
    assert_eq!(plan.levels[0][0].left, 0);
    assert_eq!(plan.levels[0][0].right, 1);
    assert_eq!(plan.levels[1].len(), 1);
    assert_eq!(plan.levels[1][0].left, 0);
    assert_eq!(plan.levels[1][0].right, 1);
}

fn generation_candidate(count: usize) -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    use neural_stream_memory_ir_core::summary_zoom::{Candidate, RawLeaf};
    Candidate {
        epoch: super::support::epoch(2),
        content: super::support::id(50),
        manifest: super::support::id(51),
        children: (0..count)
            .map(|index| super::support::id(u8::try_from(index + 1).unwrap()))
            .collect(),
        leaves: (0..count)
            .map(|index| RawLeaf {
                child: super::support::id(u8::try_from(index + 1).unwrap()),
                source: super::support::id(20),
                start_bytes: u64::try_from(index).unwrap(),
                end_bytes: u64::try_from(index + 1).unwrap(),
                chronology: i64::try_from(index + 10).unwrap(),
            })
            .collect(),
        from: 10,
        until: i64::try_from(count + 9).unwrap(),
        compiler_version: super::support::id(52),
        compiler_config: super::support::id(53),
        policy: super::support::id(54),
        authority: super::support::id(55),
        tests: vec![super::support::id(56)],
        known_loss: "none".to_string(),
        uncertainty: "unverified".to_string(),
        generation: None,
    }
}

fn generation_record(
    template: neural_stream_memory_ir_core::summary_zoom::generation::Template,
) -> neural_stream_memory_ir_core::summary_zoom::generation::Record {
    use neural_stream_memory_ir_core::summary_zoom::generation::{Decoding, Record};
    Record {
        repository_parent: super::support::epoch(40),
        input_manifest: super::support::id(41),
        input_manifest_bytes: vec![1],
        input_children: Vec::new(),
        raw_order: Vec::new(),
        raw_artifacts: Vec::new(),
        template_identity: super::support::id(42),
        template,
        input_identity: super::support::id(43),
        rendered_input: vec![1],
        model_revision: super::support::id(44),
        decoding: Decoding {
            max_output_tokens: 1,
            temperature_ppm: 0,
            top_p_ppm: 1_000_000,
            top_k: 0,
            seed: 1,
        },
        output_identity: super::support::id(45),
        output: vec![1],
    }
}

// A template total of exactly MAX_BYTES is valid; one byte more is refused.
#[test]
fn generation_validation_bounds_template_total_inclusively() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{self, Framing, Template};
    let mut record = generation_record(Template {
        framing: Framing::LengthPrefixed,
        prefix: vec![b'p'; generation::MAX_BYTES],
        separator: Vec::new(),
        suffix: Vec::new(),
    });
    assert_eq!(
        generation::validate(&generation_candidate(1), &record),
        Ok(())
    );
    record.template.suffix.push(b'x');
    assert_eq!(
        generation::validate(&generation_candidate(1), &record),
        Err(generation::Error::Bounds)
    );
    // The separator counts toward the same total as the prefix and suffix.
    let mut separated = generation_record(Template {
        framing: Framing::LengthPrefixed,
        prefix: vec![b'p'; generation::MAX_BYTES - 1],
        separator: vec![b's'],
        suffix: Vec::new(),
    });
    assert_eq!(
        generation::validate(&generation_candidate(1), &separated),
        Ok(())
    );
    separated.template.separator.push(b's');
    assert_eq!(
        generation::validate(&generation_candidate(1), &separated),
        Err(generation::Error::Bounds)
    );
    assert_eq!(
        generation::validate(
            &generation_candidate(0),
            &generation_record(Template {
                framing: Framing::LengthPrefixed,
                prefix: Vec::new(),
                separator: Vec::new(),
                suffix: Vec::new(),
            })
        ),
        Err(generation::Error::Bounds)
    );
}

// Input validation refuses each malformed source mapping and coverage shape.
#[test]
fn generation_inputs_reject_invalid_mapping_and_child_coverage() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        validate_inputs, Framing, InputChild, Template,
    };
    let verbatim = Template {
        framing: Framing::Verbatim,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    let length_prefixed = Template {
        framing: Framing::LengthPrefixed,
        ..verbatim.clone()
    };
    let candidate = generation_candidate(2);
    let raw_artifacts = vec!["raw-a".to_string(), "raw-b".to_string()];
    let raw_order = [0, 1];
    let raw = |artifact: &str, leaf: u16, minute| InputChild::Raw {
        artifact: artifact.to_string(),
        leaf,
        recorded_minute: minute,
        valid_minute: minute,
    };
    let valid = vec![raw("raw-a", 0, 10), raw("raw-b", 1, 11)];
    assert_eq!(
        validate_inputs(&candidate, &verbatim, &raw_order, &raw_artifacts, &valid),
        Ok(())
    );
    assert_eq!(
        validate_inputs(
            &candidate,
            &length_prefixed,
            &raw_order,
            &raw_artifacts,
            &valid
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    assert_eq!(
        validate_inputs(&candidate, &verbatim, &[], &[], &[],),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    let out_of_range = [1, 2];
    assert_eq!(
        validate_inputs(&candidate, &verbatim, &out_of_range, &raw_artifacts, &valid),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    let bad_minute = vec![raw("raw-a", 0, 99), raw("raw-b", 1, 11)];
    assert_eq!(
        validate_inputs(
            &candidate,
            &verbatim,
            &raw_order,
            &raw_artifacts,
            &bad_minute
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    let bad_artifact = vec![raw("wrong", 0, 10), raw("raw-b", 1, 11)];
    assert_eq!(
        validate_inputs(
            &candidate,
            &verbatim,
            &raw_order,
            &raw_artifacts,
            &bad_artifact
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );

    let candidate = generation_candidate(3);
    let raw_artifacts = vec![
        "raw-a".to_string(),
        "raw-b".to_string(),
        "raw-c".to_string(),
    ];
    let ordered = [0, 1, 2];
    // Each admitted summary carries its own content and manifest identities.
    let summary = |artifact: &str, first_leaf: u16, last_leaf| {
        let offset = 2 * u8::try_from(first_leaf).unwrap();
        InputChild::Summary {
            artifact: artifact.to_string(),
            node_epoch: super::support::epoch(30),
            content: super::support::id(31 + offset),
            manifest: super::support::id(32 + offset),
            first_leaf,
            last_leaf,
        }
    };
    let pair_summaries = vec![summary("node-a", 0, 0), summary("node-b", 1, 1)];
    let pair_candidate = generation_candidate(2);
    let pair_order = [0, 1];
    assert_eq!(
        validate_inputs(
            &pair_candidate,
            &verbatim,
            &pair_order,
            &["raw-a".to_string(), String::new()],
            &pair_summaries,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    assert_eq!(
        validate_inputs(
            &pair_candidate,
            &verbatim,
            &pair_order,
            &["raw-a".to_string(), "raw-a".to_string()],
            &pair_summaries,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    let valid_summary = |artifact: &str, first_leaf, last_leaf, node_epoch, content, manifest| {
        InputChild::Summary {
            artifact: artifact.to_string(),
            node_epoch,
            content,
            manifest,
            first_leaf,
            last_leaf,
        }
    };
    let valid_node = super::support::epoch(30);
    let valid_content = super::support::id(31);
    let valid_manifest = super::support::id(32);
    for (epoch, content, manifest) in [
        (super::support::epoch(0), valid_content, valid_manifest),
        (valid_node, super::support::id(0), valid_manifest),
        (valid_node, valid_content, super::support::id(0)),
    ] {
        let invalid_identity = vec![
            valid_summary("node-a", 0, 0, epoch, content, manifest),
            valid_summary(
                "node-b",
                1,
                1,
                valid_node,
                super::support::id(33),
                super::support::id(34),
            ),
        ];
        assert_eq!(
            validate_inputs(
                &pair_candidate,
                &verbatim,
                &pair_order,
                &["raw-a".to_string(), "raw-b".to_string()],
                &invalid_identity,
            ),
            Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
        );
    }
    for artifact in ["", "bad node"] {
        let invalid_artifact = vec![summary(artifact, 0, 0), summary("node-b", 1, 1)];
        assert_eq!(
            validate_inputs(
                &pair_candidate,
                &verbatim,
                &pair_order,
                &["raw-a".to_string(), "raw-b".to_string()],
                &invalid_artifact,
            ),
            Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
        );
    }
    let displaced_first = vec![summary("node-a", 1, 1), summary("node-b", 2, 2)];
    assert_eq!(
        validate_inputs(
            &candidate,
            &verbatim,
            &ordered,
            &raw_artifacts,
            &displaced_first
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    let one_leaf = generation_candidate(1);
    let one_artifact = vec!["raw-a".to_string()];
    let one_order = [0];
    let inverted = vec![summary("node-a", 0, 0), summary("node-b", 1, 0)];
    assert_eq!(
        validate_inputs(&one_leaf, &verbatim, &one_order, &one_artifact, &inverted),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    let beyond_end = vec![raw("raw-a", 0, 10), summary("node-b", 1, 3)];
    assert_eq!(
        validate_inputs(&candidate, &verbatim, &ordered, &raw_artifacts, &beyond_end),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    let omitted_leaf = vec![summary("node-a", 0, 0), summary("node-b", 1, 1)];
    assert_eq!(
        validate_inputs(
            &candidate,
            &verbatim,
            &ordered,
            &raw_artifacts,
            &omitted_leaf
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
    let repeated_node = vec![summary("node-a", 0, 0), summary("node-a", 1, 2)];
    assert_eq!(
        validate_inputs(
            &candidate,
            &verbatim,
            &ordered,
            &raw_artifacts,
            &repeated_node
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::generation::Error::Input)
    );
}

// Length-prefixed empty inputs still reject a supplied partial raw roster.
#[test]
fn empty_generation_inputs_reject_a_nonempty_raw_roster() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        validate_inputs, Error, Framing, Template,
    };

    let candidate = generation_candidate(2);
    let template = Template {
        framing: Framing::LengthPrefixed,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    assert_eq!(
        validate_inputs(
            &candidate,
            &template,
            &[],
            &["unbound-source".to_string()],
            &[],
        ),
        Err(Error::Input)
    );
}

// A raw-leaf order index must name an existing candidate leaf.
#[test]
fn generation_input_order_rejects_an_out_of_range_leaf() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        validate_inputs, Error, Framing, InputChild, Template,
    };

    let candidate = generation_candidate(2);
    let template = Template {
        framing: Framing::Verbatim,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    // Each admitted summary carries its own content and manifest identities.
    let summary = |artifact: &str, first_leaf: u16, last_leaf| {
        let offset = 2 * u8::try_from(first_leaf).unwrap();
        InputChild::Summary {
            artifact: artifact.to_string(),
            node_epoch: super::support::epoch(30),
            content: super::support::id(31 + offset),
            manifest: super::support::id(32 + offset),
            first_leaf,
            last_leaf,
        }
    };
    let inputs = [summary("node-a", 0, 0), summary("node-b", 1, 1)];
    assert_eq!(
        validate_inputs(
            &candidate,
            &template,
            &[0, 2],
            &["raw-a".to_string(), "raw-b".to_string()],
            &inputs,
        ),
        Err(Error::Input)
    );
}

// The raw order is a permutation, so it cannot visit one leaf twice.
#[test]
fn generation_input_order_rejects_duplicate_leaf_indices() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        validate_inputs, Error, Framing, InputChild, Template,
    };

    let candidate = generation_candidate(2);
    let template = Template {
        framing: Framing::Verbatim,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    // Each admitted summary carries its own content and manifest identities.
    let summary = |artifact: &str, first_leaf: u16, last_leaf| {
        let offset = 2 * u8::try_from(first_leaf).unwrap();
        InputChild::Summary {
            artifact: artifact.to_string(),
            node_epoch: super::support::epoch(30),
            content: super::support::id(31 + offset),
            manifest: super::support::id(32 + offset),
            first_leaf,
            last_leaf,
        }
    };
    let inputs = [summary("node-a", 0, 0), summary("node-b", 1, 1)];
    assert_eq!(
        validate_inputs(
            &candidate,
            &template,
            &[0, 0],
            &["raw-a".to_string(), "raw-b".to_string()],
            &inputs,
        ),
        Err(Error::Input)
    );
}

// Admitted summary inputs accept exact ranges and repository IDs containing '_' or '/'.
#[test]
fn generation_summary_inputs_accept_exact_ranges_and_repository_ids() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        validate_inputs, Framing, InputChild, Template,
    };

    let candidate = generation_candidate(2);
    let template = Template {
        framing: Framing::Verbatim,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    // Each admitted summary carries its own content and manifest identities.
    let summary = |artifact: &str, first_leaf: u16, last_leaf| {
        let offset = 2 * u8::try_from(first_leaf).unwrap();
        InputChild::Summary {
            artifact: artifact.to_string(),
            node_epoch: super::support::epoch(30),
            content: super::support::id(31 + offset),
            manifest: super::support::id(32 + offset),
            first_leaf,
            last_leaf,
        }
    };
    let inputs = [summary("node_one", 0, 0), summary("node/two", 1, 1)];
    assert_eq!(
        validate_inputs(
            &candidate,
            &template,
            &[0, 1],
            &["raw-a".to_string(), "raw-b".to_string()],
            &inputs,
        ),
        Ok(())
    );
}

// Admitted summary children are distinct candidates other than the one being
// generated: two summary children sharing a content or manifest identity, or
// either child (also beside a raw child) carrying the candidate's own, are
// refused.
#[test]
fn generation_summary_inputs_refuse_repeated_or_own_identities() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        validate_inputs, Error, Framing, InputChild, Template,
    };

    let candidate = generation_candidate(2);
    let template = Template {
        framing: Framing::Verbatim,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    let raw_artifacts = ["raw-a".to_string(), "raw-b".to_string()];
    let summary = |artifact: &str, leaf: u16, (content, manifest): (u8, u8)| InputChild::Summary {
        artifact: artifact.to_string(),
        node_epoch: super::support::epoch(30),
        content: super::support::id(content),
        manifest: super::support::id(manifest),
        first_leaf: leaf,
        last_leaf: leaf,
    };
    let raw = InputChild::Raw {
        artifact: "raw-a".to_string(),
        leaf: 0,
        recorded_minute: 10,
        valid_minute: 10,
    };
    let check = |first: InputChild, second: InputChild| {
        validate_inputs(
            &candidate,
            &template,
            &[0, 1],
            &raw_artifacts,
            &[first, second],
        )
    };
    let own = (
        candidate.content.digest_bytes()[0],
        candidate.manifest.digest_bytes()[0],
    );
    assert_eq!(own, (50, 51));
    assert_eq!(
        check(
            summary("node-a", 0, (31, 32)),
            summary("node-b", 1, (33, 34))
        ),
        Ok(())
    );
    assert_eq!(check(raw.clone(), summary("node-b", 1, (33, 34))), Ok(()));
    for (first, second) in [
        // Shared content and manifest, content only, or manifest only.
        ((31, 32), (31, 32)),
        ((31, 32), (31, 34)),
        ((31, 32), (33, 32)),
        // The candidate's own content or manifest, in either child.
        ((50, 32), (33, 34)),
        ((31, 51), (33, 34)),
        ((31, 32), (50, 34)),
        ((31, 32), (33, 51)),
    ] {
        assert_eq!(
            check(summary("node-a", 0, first), summary("node-b", 1, second)),
            Err(Error::Input)
        );
    }
    for own_identity in [(50, 34), (33, 51)] {
        assert_eq!(
            check(raw.clone(), summary("node-b", 1, own_identity)),
            Err(Error::Input)
        );
    }
}

#[test]
fn odd_children_are_promoted_without_one_child_model_calls(
) -> Result<(), neural_stream_memory_ir_core::summary_zoom::evaluation::Error> {
    for (leaves, merges, zoom_first, zoom_last) in
        [(1, 0, 0, 0), (5, 4, 4, 4), (7, 6, 6, 6), (8, 7, 6, 7)]
    {
        let plan = neural_stream_memory_ir_core::summary_zoom::evaluation::plan(leaves)?;
        let actual_merges: usize = plan.levels.iter().map(Vec::len).sum();
        assert_eq!(actual_merges, merges);
        assert_eq!(
            (plan.zoom_first_leaf, plan.zoom_last_leaf),
            (zoom_first, zoom_last)
        );
        assert!(plan.levels.len() <= 3);
        assert!(plan
            .levels
            .iter()
            .flatten()
            .all(|pair| pair.left.checked_add(1) == Some(pair.right)));
    }
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::plan(0),
        Err(neural_stream_memory_ir_core::summary_zoom::evaluation::Error::Leaves)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::plan(9),
        Err(neural_stream_memory_ir_core::summary_zoom::evaluation::Error::Leaves)
    );
    Ok(())
}

#[test]
fn equal_content_and_time_keep_distinct_artifacts_in_chronological_mapping() {
    let identity = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([1; 32]);
    let page_order = [
        neural_stream_memory_ir_core::summary_zoom::evaluation::Chronology {
            artifact: "later",
            content: identity,
            recorded_minute: 3,
            valid_minute: 3,
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Chronology {
            artifact: "same-b",
            content: identity,
            recorded_minute: 1,
            valid_minute: 1,
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Chronology {
            artifact: "same-a",
            content: identity,
            recorded_minute: 1,
            valid_minute: 1,
        },
    ];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::chronological_indices(&page_order),
        Ok(vec![2, 1, 0])
    );
    let duplicate = [
        neural_stream_memory_ir_core::summary_zoom::evaluation::Chronology {
            artifact: "same-a",
            content: identity,
            recorded_minute: 0,
            valid_minute: 0,
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Chronology {
            artifact: "same-a",
            content: identity,
            recorded_minute: 1,
            valid_minute: 1,
        },
    ];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::chronological_indices(&duplicate),
        Err(neural_stream_memory_ir_core::summary_zoom::evaluation::Error::Membership)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::chronological_indices(&[]),
        Err(neural_stream_memory_ir_core::summary_zoom::evaluation::Error::Membership)
    );
    let empty_artifact = [
        neural_stream_memory_ir_core::summary_zoom::evaluation::Chronology {
            artifact: "",
            content: identity,
            recorded_minute: 0,
            valid_minute: 0,
        },
    ];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::chronological_indices(
            &empty_artifact
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::evaluation::Error::Membership)
    );
    let absent_content = [
        neural_stream_memory_ir_core::summary_zoom::evaluation::Chronology {
            artifact: "valid-artifact",
            content: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]),
            recorded_minute: 0,
            valid_minute: 0,
        },
    ];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::chronological_indices(
            &absent_content
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::evaluation::Error::Membership)
    );

    // A roster of sixty-four sources maps in full; sixty-five is refused.
    let names: Vec<String> = (0..65).map(|index| format!("source-{index:02}")).collect();
    let roster: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(index, artifact)| {
            neural_stream_memory_ir_core::summary_zoom::evaluation::Chronology {
                artifact,
                content: identity,
                recorded_minute: i64::try_from(index).unwrap_or_default(),
                valid_minute: 0,
            }
        })
        .collect();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::chronological_indices(
            &roster[..64]
        ),
        Ok((0..64).collect())
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::chronological_indices(&roster),
        Err(neural_stream_memory_ir_core::summary_zoom::evaluation::Error::Membership)
    );
}

#[test]
fn synthetic_oracle_resolves_domain_updates_without_erasing_historical_observations() {
    let claims = [
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "a-s0",
            bytes: b"first value=H17\n",
            is_target: true,
            slot: 0,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "a-s1",
            bytes: b"other value=X00\n",
            is_target: false,
            slot: 1,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "a-s2",
            bytes: b"revised value=H23\n",
            is_target: true,
            slot: 2,
            replaces: &[0],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "a-s5",
            bytes: b"conflict value=H44\n",
            is_target: true,
            slot: 5,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "a-s7",
            bytes: b"resolved value=H62\n",
            is_target: true,
            slot: 7,
            replaces: &[2, 5],
        },
    ];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::resolve(&claims[..3], false),
        Ok(
            neural_stream_memory_ir_core::summary_zoom::evaluation::Resolution::Value {
                value: "H23",
                id: "a-s2"
            }
        )
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::resolve(&claims[..4], false),
        Ok(
            neural_stream_memory_ir_core::summary_zoom::evaluation::Resolution::Conflict(vec![
                "a-s2", "a-s5"
            ])
        )
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::resolve(&claims, false),
        Ok(
            neural_stream_memory_ir_core::summary_zoom::evaluation::Resolution::Value {
                value: "H62",
                id: "a-s7"
            }
        )
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::resolve(&claims, true),
        Ok(neural_stream_memory_ir_core::summary_zoom::evaluation::Resolution::Unavailable)
    );
}

// An empty visible source roster has no eligible conclusion.
#[test]
fn synthetic_oracle_empty_source_set_is_unavailable() {
    use neural_stream_memory_ir_core::summary_zoom::evaluation::{resolve, Resolution};

    assert_eq!(resolve(&[], false), Ok(Resolution::Unavailable));
}

// The rendered-input cap is inclusive: a model input of exactly the declared
// maximum renders, and one byte more is refused before any allocation grows.
#[test]
fn rendered_input_cap_is_inclusive_and_exclusive_by_one(
) -> Result<(), neural_stream_memory_ir_core::summary_zoom::generation::Error> {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        bounded_length, render, Error, Framing, Template, MAX_BYTES,
    };

    let limit = u32::try_from(MAX_BYTES).map_err(|_| Error::Bounds)?;
    let verbatim = Template {
        framing: Framing::Verbatim,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    assert_eq!(
        bounded_length(
            &verbatim,
            &[u64::try_from(MAX_BYTES).map_err(|_| Error::Bounds)?]
        ),
        Ok(limit)
    );
    let child = vec![7_u8; MAX_BYTES];
    let rendered = render(&verbatim, &[child.as_slice()])?;
    assert_eq!(rendered.len(), MAX_BYTES);
    assert_eq!(&rendered[..1], &[7_u8]);
    assert_eq!(
        bounded_length(
            &verbatim,
            &[u64::try_from(MAX_BYTES).map_err(|_| Error::Bounds)? + 1]
        ),
        Err(Error::Bounds)
    );

    // Length-prefixed framing charges eight bytes per child against the same cap.
    let prefixed = Template {
        framing: Framing::LengthPrefixed,
        ..verbatim
    };
    assert_eq!(
        bounded_length(
            &prefixed,
            &[u64::try_from(MAX_BYTES - 8).map_err(|_| Error::Bounds)?]
        ),
        Ok(limit)
    );
    assert_eq!(
        bounded_length(
            &prefixed,
            &[u64::try_from(MAX_BYTES - 7).map_err(|_| Error::Bounds)?]
        ),
        Err(Error::Bounds)
    );
    Ok(())
}

// Ordered spans are bounded before any content is read, and a generated record
// needs non-absent identities, non-empty bytes, and a bounded decoding table.
#[test]
fn span_counts_and_record_fields_are_bounded() -> Result<(), &'static str> {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        bounded_length, render, validate, Decoding, Error, Framing, Record, Template,
    };

    let template = Template {
        framing: Framing::LengthPrefixed,
        prefix: b"[".to_vec(),
        separator: b"|".to_vec(),
        suffix: b"]".to_vec(),
    };
    assert_eq!(bounded_length(&template, &[]), Err(Error::Bounds));
    assert_eq!(bounded_length(&template, &[0_u64; 65]), Err(Error::Bounds));
    let wide = [b"x".as_slice(); 65];
    assert_eq!(render(&template, &wide), Err(Error::Bounds));

    let candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: crate::support::epoch(30),
        content: crate::support::id(31),
        manifest: crate::support::id(32),
        children: vec![crate::support::id(33)],
        leaves: vec![neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: crate::support::id(33),
            source: crate::support::id(34),
            start_bytes: 0,
            end_bytes: 10,
            chronology: 15,
        }],
        from: 10,
        until: 20,
        compiler_version: crate::support::id(35),
        compiler_config: crate::support::id(36),
        policy: crate::support::id(37),
        authority: crate::support::id(38),
        tests: vec![crate::support::id(39)],
        known_loss: String::new(),
        uncertainty: String::new(),
        generation: None,
    };
    let record = |parent: u8, revision: u8, decoding: Decoding| Record {
        repository_parent: crate::support::epoch(parent),
        input_manifest: crate::support::id(40),
        input_manifest_bytes: b"manifest".to_vec(),
        input_children: Vec::new(),
        raw_order: Vec::new(),
        raw_artifacts: Vec::new(),
        template_identity: crate::support::id(41),
        template: template.clone(),
        input_identity: crate::support::id(42),
        rendered_input: b"[|]".to_vec(),
        model_revision: crate::support::id(revision),
        decoding,
        output_identity: crate::support::id(43),
        output: b"summary".to_vec(),
    };
    let decoding = Decoding {
        max_output_tokens: 8,
        temperature_ppm: 0,
        top_p_ppm: 900_000,
        top_k: 40,
        seed: 7,
    };
    assert_eq!(validate(&candidate, &record(1, 2, decoding)), Ok(()));
    assert_eq!(
        validate(&candidate, &record(0, 2, decoding)),
        Err(Error::Bounds)
    );
    assert_eq!(
        validate(&candidate, &record(1, 0, decoding)),
        Err(Error::Bounds)
    );
    let mut unbounded = decoding;
    unbounded.max_output_tokens = 0;
    assert_eq!(
        validate(&candidate, &record(1, 2, unbounded)),
        Err(Error::Bounds)
    );
    let mut hot = decoding;
    hot.temperature_ppm = 1_000_001;
    assert_eq!(validate(&candidate, &record(1, 2, hot)), Err(Error::Bounds));
    let mut deep = decoding;
    deep.top_k = 4097;
    assert_eq!(
        validate(&candidate, &record(1, 2, deep)),
        Err(Error::Bounds)
    );

    for strip in [
        (|record: &mut Record| record.input_manifest_bytes.clear()) as fn(&mut Record),
        |record: &mut Record| record.rendered_input.clear(),
        |record: &mut Record| record.output.clear(),
    ] {
        let mut stripped = record(1, 2, decoding);
        strip(&mut stripped);
        assert_eq!(validate(&candidate, &stripped), Err(Error::Bounds));
    }
    Ok(())
}

// Every recorded generation byte field accepts the exact cap and rejects one byte over.
#[test]
fn generation_record_byte_fields_use_inclusive_maximums() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{self, Framing, Record, Template};

    // The declared field cap is 128 KiB, spelled here independently of MAX_BYTES.
    let candidate = generation_candidate(1);
    let setters: [fn(&mut Record, usize); 3] = [
        |record, length| record.input_manifest_bytes = vec![b'x'; length],
        |record, length| record.rendered_input = vec![b'x'; length],
        |record, length| record.output = vec![b'x'; length],
    ];
    for set_length in setters {
        let template = Template {
            framing: Framing::LengthPrefixed,
            prefix: Vec::new(),
            separator: Vec::new(),
            suffix: Vec::new(),
        };
        let mut record = generation_record(template.clone());
        set_length(&mut record, 131_072);
        assert_eq!(generation::validate(&candidate, &record), Ok(()));
        set_length(&mut record, 131_073);
        assert_eq!(
            generation::validate(&candidate, &record),
            Err(generation::Error::Bounds)
        );
    }
}

// Candidate child/leaf cardinality is an independent generation invariant.
#[test]
fn generation_validation_rejects_nonempty_mismatched_child_rosters() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{self, Framing, Template};

    let mut candidate = generation_candidate(2);
    candidate.children.pop();
    let record = generation_record(Template {
        framing: Framing::LengthPrefixed,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    });
    assert_eq!(
        generation::validate(&candidate, &record),
        Err(generation::Error::Bounds)
    );
}

// Verbatim generation evidence cannot omit the actual child lines.
#[test]
fn generation_validation_requires_verbatim_input_children() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{self, Error, Framing, Template};

    let candidate = generation_candidate(1);
    let record = generation_record(Template {
        framing: Framing::Verbatim,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    });
    assert_eq!(generation::validate(&candidate, &record), Err(Error::Input));
}

// Decoding maxima include exactly one million ppm and top-k 4096.
#[test]
fn decoding_limits_reject_excess_and_accept_the_exact_boundary() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        self, Decoding, Framing, Template,
    };

    let candidate = generation_candidate(1);
    let template = Template {
        framing: Framing::LengthPrefixed,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    let mut record = generation_record(template);
    record.decoding = Decoding {
        max_output_tokens: 1,
        temperature_ppm: 1_000_000,
        top_p_ppm: 1_000_001,
        top_k: 4096,
        seed: 1,
    };
    assert_eq!(
        generation::validate(&candidate, &record),
        Err(generation::Error::Bounds)
    );

    record.decoding.top_p_ppm = 1_000_000;
    assert_eq!(generation::validate(&candidate, &record), Ok(()));
}

// JSON control bytes and the final BMP scalar remain valid ASCII escapes.
#[test]
fn ascii_generation_escapes_controls_and_the_bmp_boundary() {
    use neural_stream_memory_ir_core::summary_zoom::generation::ascii::{self, SourceLine};

    let control = ascii::source_line(SourceLine {
        id: "control",
        recorded_minute: 0,
        valid_minute: 0,
        bytes: "\u{1}".as_bytes(),
    })
    .expect("control characters are escaped");
    assert_eq!(control, b"control recorded=0 valid=0 bytes=\"\\u0001\"\n");

    let bmp_boundary = ascii::source_line(SourceLine {
        id: "bmp",
        recorded_minute: 0,
        valid_minute: 0,
        bytes: "\u{ffff}".as_bytes(),
    })
    .expect("the final BMP scalar is escaped as one code unit");
    assert_eq!(bmp_boundary, b"bmp recorded=0 valid=0 bytes=\"\\uffff\"\n");
}

// The oracle refuses more than eight claims, empty or repeated identities, and
// lets only an eligible target close an earlier target slot.
#[test]
fn oracle_membership_and_replacement_eligibility_are_bounded() {
    use neural_stream_memory_ir_core::summary_zoom::evaluation::{
        resolve, Claim, Error, Resolution,
    };

    let claim = |id: &'static str,
                 bytes: &'static [u8],
                 is_target: bool,
                 slot: u8,
                 replaces: &'static [u8]| Claim {
        id,
        bytes,
        is_target,
        slot,
        replaces,
    };
    let observed = [
        claim("t0", b"value=H10\n", true, 0, &[]),
        claim("o1", b"value=H99\n", false, 1, &[0]),
    ];
    let observe = resolve(&observed, false);
    assert_eq!(
        observe,
        Ok(Resolution::Value {
            value: "H10",
            id: "t0"
        })
    );

    let crowded = [
        claim("t0", b"value=H10\n", true, 0, &[]),
        claim("f1", b"value=H11\n", false, 1, &[]),
        claim("f2", b"value=H11\n", false, 2, &[]),
        claim("f3", b"value=H11\n", false, 3, &[]),
        claim("f4", b"value=H11\n", false, 4, &[]),
        claim("f5", b"value=H11\n", false, 5, &[]),
        claim("f6", b"value=H11\n", false, 6, &[]),
        claim("f7", b"value=H11\n", false, 7, &[]),
        claim("f8", b"value=H11\n", false, 8, &[]),
    ];
    assert_eq!(resolve(&crowded, false), Err(Error::Membership));

    assert_eq!(
        resolve(
            &[
                claim("t0", b"value=H10\n", true, 0, &[]),
                claim("t0", b"value=H12\n", false, 3, &[]),
            ],
            false
        ),
        Err(Error::Membership)
    );
    assert_eq!(
        resolve(
            &[
                claim("t0", b"value=H10\n", true, 0, &[]),
                claim("t1", b"value=H13\n", false, 0, &[]),
            ],
            false
        ),
        Err(Error::Membership)
    );
    assert_eq!(
        resolve(&[claim("", b"value=H10\n", true, 0, &[])], false),
        Err(Error::Membership)
    );
}

// Charter permits at most 64 records, and a claim whose bytes do not contain a
// complete value token is a membership refusal rather than an index overrun.
#[test]
fn chronology_and_oracle_inputs_are_bounded() {
    use neural_stream_memory_ir_core::summary_zoom::evaluation::{
        resolve, Chronology, Claim, Error, Resolution,
    };

    let mut crowded = Vec::with_capacity(65);
    for index in 0..65_u8 {
        let artifact: &'static str = Box::leak(format!("a{index}").into_boxed_str());
        crowded.push(Chronology {
            artifact,
            content: crate::support::id(index),
            recorded_minute: i64::from(index),
            valid_minute: i64::from(index),
        });
    }
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::chronological_indices(&crowded),
        Err(Error::Membership)
    );

    let short = [Claim {
        id: "short",
        bytes: b"x",
        is_target: true,
        slot: 0,
        replaces: &[],
    }];
    assert_eq!(resolve(&short, false), Err(Error::Membership));
    assert_eq!(
        resolve(
            &[Claim {
                id: "no-value",
                bytes: b"value=",
                is_target: true,
                slot: 0,
                replaces: &[],
            }],
            false,
        ),
        Err(Error::Membership)
    );
    assert_eq!(
        resolve(
            &[Claim {
                id: "value",
                bytes: b"value=H10\n",
                is_target: true,
                slot: 0,
                replaces: &[],
            }],
            false,
        ),
        Ok(Resolution::Value {
            value: "H10",
            id: "value"
        })
    );
}

// Oversized but valid UTF-8 source bytes fail the source-line size precheck as Bounds.
#[test]
fn ascii_source_line_rejects_oversized_lower_bound() {
    use neural_stream_memory_ir_core::summary_zoom::generation::ascii::{self, Error, SourceLine};

    let bytes = vec![b'x'; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES + 1];
    assert_eq!(
        ascii::source_line(SourceLine {
            id: "source",
            recorded_minute: 0,
            valid_minute: 0,
            bytes: &bytes,
        }),
        Err(Error::Bounds)
    );
}

// Oversized but otherwise valid candidate bytes fail the admitted-line precheck as Bounds.
#[test]
fn ascii_admitted_line_rejects_oversized_lower_bound() {
    use neural_stream_memory_ir_core::summary_zoom::generation::ascii::{
        self, AdmittedLine, Error,
    };

    let bytes = vec![b'x'; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES];
    assert_eq!(
        ascii::admitted_line(AdmittedLine {
            id: "node",
            children: &["child"],
            bytes: &bytes,
        }),
        Err(Error::Bounds)
    );
}

// Escaped control bytes pass the raw-size precheck but remain bounded after ASCII expansion.
#[test]
fn ascii_control_escape_limit_reports_bounds() {
    use neural_stream_memory_ir_core::summary_zoom::generation::ascii::{self, Error, SourceLine};

    let bytes =
        vec![1_u8; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES / 6 + 10];
    assert_eq!(
        ascii::source_line(SourceLine {
            id: "s",
            recorded_minute: 0,
            valid_minute: 0,
            bytes: &bytes,
        }),
        Err(Error::Bounds)
    );
}

// A nearly full valid identifier reaches the decimal-width check after exact bounded framing.
#[test]
fn ascii_timestamp_width_limit_reports_bounds() {
    use neural_stream_memory_ir_core::summary_zoom::generation::ascii::{self, Error, SourceLine};

    let id = "s".repeat(
        neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES - b" recorded=".len(),
    );
    assert_eq!(
        ascii::source_line(SourceLine {
            id: &id,
            recorded_minute: 0,
            valid_minute: 0,
            bytes: b"",
        }),
        Err(Error::Bounds)
    );
}
