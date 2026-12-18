fn fixture_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/memory_ir_typed_core/fixtures/invalidation_v2.json")
}

#[test]
fn shared_fixture_matches_the_frozen_oracle() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(fixture_path())?;
    let suite: neural_stream_memory_ir_shell::fixture::model::Suite =
        serde_json::from_slice(&bytes)?;
    let observations = neural_stream_memory_ir_shell::fixture::execute_suite(&suite)?;
    assert_eq!(observations.len(), 3);
    assert!(observations.iter().all(|case| case.exact_match));
    Ok(())
}

#[test]
fn unknown_fixture_schema_fails_closed() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(fixture_path())?;
    let mut suite: neural_stream_memory_ir_shell::fixture::model::Suite =
        serde_json::from_slice(&bytes)?;
    suite.schema = "neural-stream.memory-ir-invalidation-fixtures.v3".to_string();
    assert!(matches!(
        neural_stream_memory_ir_shell::fixture::execute_suite(&suite),
        Err(neural_stream_memory_ir_shell::fixture::model::Error::UnsupportedSchema(_))
    ));
    Ok(())
}

#[test]
fn unknown_relation_fails_without_calling_a_nearby_policy() -> Result<(), Box<dyn std::error::Error>>
{
    let bytes = std::fs::read(fixture_path())?;
    let mut suite: neural_stream_memory_ir_shell::fixture::model::Suite =
        serde_json::from_slice(&bytes)?;
    let Some(case) = suite.cases.first_mut() else {
        return Err(std::io::Error::other("fixture suite has no cases").into());
    };
    assert!(!case.id.is_empty());
    let Some(edge) = case.edges.first_mut() else {
        return Err(std::io::Error::other("fixture case has no edges").into());
    };
    edge.relation = "approximately-derived".to_string();
    assert_eq!(
        neural_stream_memory_ir_shell::fixture::execute_suite(&suite),
        Err(
            neural_stream_memory_ir_shell::fixture::model::Error::UnknownRelation(
                "approximately-derived".to_string()
            )
        )
    );
    Ok(())
}
