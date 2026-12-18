fn projection(
    draft: super::training_fixtures::Draft,
) -> super::training_fixtures::TestResult<
    neural_stream_memory_ir_shell::materialization::training::Projection,
> {
    let request = super::training_fixtures::admit(draft)?;
    neural_stream_memory_ir_shell::materialization::training::project(&request)
        .map_err(|error| format!("{error:?}"))
}

#[test]
fn canonical_request_repeats_and_rejects_corrupt_or_trailing_bytes()
-> super::training_fixtures::TestResult {
    let draft = super::training_fixtures::draft()?;
    let request = super::training_fixtures::admit(draft.clone())?;
    let first = projection(draft.clone())?;
    assert_eq!(first, projection(draft)?);
    assert_eq!(
        first.binding.digest_bytes(),
        *blake3::hash(&first.packed).as_bytes()
    );
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::training::verify(&request, &first.packed),
        Ok(())
    );
    let mut corrupted = first.packed.clone();
    corrupted[0] ^= 0xff;
    let mut trailing = first.packed;
    trailing.push(0);
    for bytes in [corrupted, trailing, vec![]] {
        assert!(
            neural_stream_memory_ir_shell::materialization::training::verify(&request, &bytes)
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn all_metadata_and_native_build_fields_change_the_canonical_binding()
-> super::training_fixtures::TestResult {
    let original = super::training_fixtures::draft()?;
    let baseline = projection(original.clone())?;
    for index in 0..19 {
        let mut changed = original.clone();
        super::training_metadata::change(&mut changed, index, super::training_fixtures::id(99));
        if index == 10 {
            changed.inputs.coordinator = Some(
                neural_stream_memory_ir_core::materialization::CoordinatorBinding {
                    action_protocol: super::training_fixtures::id(18),
                    repository_epoch: super::training_fixtures::id(99),
                },
            );
        }
        assert_ne!(projection(changed)?.binding, baseline.binding);
    }
    for index in 0..9 {
        let mut changed = original.clone();
        super::training_fixtures::change_build(
            &mut changed,
            index,
            super::training_fixtures::id(99),
        );
        assert_ne!(projection(changed)?.binding, baseline.binding);
    }
    Ok(())
}

#[test]
fn every_resource_ceiling_is_bound_not_just_the_policy_name() -> super::training_fixtures::TestResult
{
    let original = super::training_fixtures::draft()?;
    let baseline = projection(original.clone())?;
    for index in 0..6 {
        let mut changed = original.clone();
        super::training_fixtures::change_limit(&mut changed.limits, index, 1);
        let updated = projection(changed)?;
        assert_ne!(updated.binding, baseline.binding);
        assert_ne!(updated.packed, baseline.packed);
    }
    Ok(())
}

#[test]
fn source_identity_and_optional_coordinator_fields_are_not_lost()
-> super::training_fixtures::TestResult {
    let original = super::training_fixtures::draft()?;
    let baseline = projection(original.clone())?;
    let mut cases = vec![original.clone(); 5];
    cases[0].inputs.sources[0].content = super::training_fixtures::id(99);
    cases[1].inputs.coordinator = None;
    cases[2].inputs.fallback.kind =
        neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase;
    cases[3].inputs.coordinator = Some(
        neural_stream_memory_ir_core::materialization::CoordinatorBinding {
            action_protocol: super::training_fixtures::id(99),
            repository_epoch: original.inputs.repository_epoch,
        },
    );
    cases[4].inputs.sources[0].role =
        neural_stream_memory_ir_core::materialization::SourceRole::ReadAtInference;
    for changed in cases {
        assert_ne!(projection(changed)?.binding, baseline.binding);
    }
    let mut renamed = original;
    renamed.inputs.sources[0].artifact =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("different-source")
            .map_err(|error| format!("{error:?}"))?;
    assert_ne!(projection(renamed)?.binding, baseline.binding);
    Ok(())
}

// A length prefix that would overflow the pinned decoder is refused without a panic.
#[test]
fn verification_refuses_an_overflowing_length_prefix() -> super::training_fixtures::TestResult {
    let draft = super::training_fixtures::draft()?;
    let request = super::training_fixtures::admit(draft.clone())?;
    let packed = projection(draft)?.packed;
    let overflowing = [
        0xb0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
    ];
    let string_tag = packed
        .iter()
        .position(|byte| *byte == 0xb1)
        .ok_or("the request encodes a string")?;
    let mut inside = packed[..=string_tag].to_vec();
    inside.extend_from_slice(&overflowing[1..]);
    inside.extend_from_slice(&packed[string_tag + 2..]);
    for bytes in [overflowing.to_vec(), inside] {
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::verify(&request, &bytes),
            Err(neural_stream_memory_ir_shell::materialization::training::Error::Projection)
        );
    }
    Ok(())
}

#[test]
fn packed_bytes_of_one_source_role_do_not_verify_for_the_other()
-> super::training_fixtures::TestResult {
    let internalized = super::training_fixtures::draft()?;
    assert_eq!(
        internalized.inputs.sources[0].role,
        neural_stream_memory_ir_core::materialization::SourceRole::Internalized
    );
    let mut read_at_inference = internalized.clone();
    read_at_inference.inputs.sources[0].role =
        neural_stream_memory_ir_core::materialization::SourceRole::ReadAtInference;
    for (request, other) in [
        (internalized.clone(), read_at_inference.clone()),
        (read_at_inference, internalized),
    ] {
        let own = projection(request.clone())?;
        let request = super::training_fixtures::admit(request)?;
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::verify(&request, &own.packed),
            Ok(())
        );
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::training::verify(
                &request,
                &projection(other)?.packed
            ),
            Err(neural_stream_memory_ir_shell::materialization::training::Error::Projection)
        );
    }
    Ok(())
}
