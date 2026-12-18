// A complete manifest is admitted with every binding unchanged, and its
// sources come back ordered by artifact whatever order the draft used.
// r[verify parametric_memory.manifest]
#[test]
fn a_complete_store_is_admitted_with_its_sources_in_artifact_order() -> super::support::TestResult {
    let input = super::support::draft()?;
    assert_eq!(super::support::admit(input.clone())?.bindings(), &input);
    let mut reversed = input.clone();
    reversed.sources.reverse();
    assert_ne!(reversed, input);
    assert_eq!(super::support::admit(reversed)?.bindings(), &input);
    // Content order is the reverse of artifact order here, so only an
    // artifact sort gives a, b, c.
    let mut scrambled = input.clone();
    scrambled.sources = vec![
        super::support::source("source-c", 3)?,
        super::support::source("source-a", 5)?,
        super::support::source("source-b", 4)?,
    ];
    let mut ordered = scrambled.clone();
    ordered.sources = vec![
        super::support::source("source-a", 5)?,
        super::support::source("source-b", 4)?,
        super::support::source("source-c", 3)?,
    ];
    assert_eq!(super::support::admit(scrambled)?.bindings(), &ordered);
    Ok(())
}

// No distinctness rule separates the encoder, retriever, and reader: one
// system may use the same weights and recipe for all three.
// r[verify parametric_memory.manifest]
#[test]
fn the_encoder_retriever_and_reader_may_share_weights() -> super::support::TestResult {
    let mut input = super::support::draft()?;
    input.retriever = input.encoder;
    input.reader =
        neural_stream_memory_ir_core::patch::ModelIdentity::from_content(input.encoder.weights);
    assert_eq!(super::support::admit(input.clone())?.bindings(), &input);
    Ok(())
}

// Each of the fifteen identity bindings, and each encoded source's content, is
// required, and an absent one is refused under its own field name.
// r[verify parametric_memory.manifest]
#[test]
fn each_absent_binding_is_refused_by_its_own_field() -> super::support::TestResult {
    let mut fields = std::collections::BTreeSet::new();
    for index in 0..super::support::IDENTITY_FIELDS {
        let (input, field) = super::support::without_identity(index)?;
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_store(input),
            Err(super::support::Failure::MissingIdentity(field))
        );
        assert!(fields.insert(field), "{field} is reported twice");
    }
    assert_eq!(fields.len(), 15);
    for position in [0, 1] {
        let mut input = super::support::draft()?;
        input.sources[position].content = super::support::identity(0);
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_store(input),
            Err(super::support::Failure::MissingIdentity("source.content"))
        );
    }
    Ok(())
}

// A store encodes at least one and at most MAX_SOURCES sources.
// r[verify parametric_memory.manifest]
#[test]
fn source_count_bounds_are_inclusive() -> super::support::TestResult {
    let bound = neural_stream_memory_ir_core::latent::MAX_SOURCES;
    assert_eq!(bound, 1024);
    let mut input = super::support::draft()?;
    input.sources.clear();
    assert_eq!(
        neural_stream_memory_ir_core::latent::admit_store(input.clone()),
        Err(super::support::Failure::InvalidSourceCount)
    );
    for count in [1, bound] {
        input.sources = (0..count)
            .map(|index| super::support::source(&format!("source-{index:04}"), 3))
            .collect::<super::support::TestResult<Vec<_>>>()?;
        assert_eq!(super::support::admit(input.clone())?.bindings(), &input);
    }
    input
        .sources
        .push(super::support::source("source-over-bound", 3)?);
    assert_eq!(
        neural_stream_memory_ir_core::latent::admit_store(input),
        Err(super::support::Failure::InvalidSourceCount)
    );
    Ok(())
}

// An artifact is encoded once: a repeat is refused whether it repeats the
// content or not, next to the first entry or after another source.
// r[verify parametric_memory.manifest]
#[test]
fn a_repeated_artifact_is_refused_wherever_it_appears() -> super::support::TestResult {
    for (position, content) in [(1, 3), (1, 9), (2, 3), (2, 9)] {
        let mut input = super::support::draft()?;
        input.sources.push(super::support::source("source-c", 5)?);
        input
            .sources
            .insert(position, super::support::source("source-a", content)?);
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_store(input),
            Err(super::support::Failure::DuplicateSource),
            "repeat at {position} with content {content}"
        );
    }
    Ok(())
}

// Rows per query and the embedding dimension are each at least one and at most
// their bound, inclusive.
// r[verify parametric_memory.manifest]
#[test]
fn row_shape_bounds_are_inclusive() -> super::support::TestResult {
    let rows = neural_stream_memory_ir_core::latent::MAX_ROWS;
    let width = neural_stream_memory_ir_core::latent::MAX_EMBEDDING_DIMENSION;
    assert_eq!((rows, width), (1024, 65_536));
    for (shape_rows, shape_width) in [(1, 4096), (rows, 4096), (16, 1), (16, width)] {
        let mut input = super::support::draft()?;
        input.shape.rows = shape_rows;
        input.shape.embedding_dimension = shape_width;
        assert_eq!(super::support::admit(input.clone())?.bindings(), &input);
    }
    for (shape_rows, shape_width) in [(0, 4096), (rows + 1, 4096), (16, 0), (16, width + 1)] {
        let mut input = super::support::draft()?;
        input.shape.rows = shape_rows;
        input.shape.embedding_dimension = shape_width;
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_store(input),
            Err(super::support::Failure::InvalidShape),
            "{shape_rows} rows of {shape_width}"
        );
    }
    Ok(())
}

// Refusals have a fixed precedence: identities, then the source count, then
// every source content, then repeated artifacts, then the shape. The error
// does not depend on the order of the source list.
// r[verify parametric_memory.manifest]
#[test]
fn refusals_keep_a_fixed_precedence_in_any_source_order() -> super::support::TestResult {
    let mut cases = Vec::new();
    let mut input = super::support::draft()?;
    input.evaluation_report = super::support::identity(0);
    input.sources.clear();
    cases.push((
        input,
        super::support::Failure::MissingIdentity("evaluation_report"),
    ));
    let mut input = super::support::draft()?;
    input.sources = (0..=neural_stream_memory_ir_core::latent::MAX_SOURCES)
        .map(|index| super::support::source(&format!("source-{index:04}"), 3))
        .collect::<super::support::TestResult<Vec<_>>>()?;
    input.sources[0].content = super::support::identity(0);
    cases.push((input, super::support::Failure::InvalidSourceCount));
    let mut input = super::support::draft()?;
    input.sources = vec![
        super::support::source("source-a", 3)?,
        super::support::source("source-a", 9)?,
        super::support::source("source-b", 0)?,
    ];
    cases.push((
        input,
        super::support::Failure::MissingIdentity("source.content"),
    ));
    let mut input = super::support::draft()?;
    input.sources.push(super::support::source("source-a", 3)?);
    input.shape.rows = 0;
    cases.push((input, super::support::Failure::DuplicateSource));
    for (input, expected) in cases {
        let mut reversed = input.clone();
        reversed.sources.reverse();
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_store(input),
            Err(expected)
        );
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_store(reversed),
            Err(expected)
        );
    }
    Ok(())
}
