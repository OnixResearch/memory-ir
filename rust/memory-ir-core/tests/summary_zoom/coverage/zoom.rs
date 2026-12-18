fn candidate() -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    let leaves = [11u8, 12].map(
        |value| neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: super::support::id(value),
            source: super::support::id(value.saturating_add(20)),
            start_bytes: 1,
            end_bytes: 5,
            chronology: 10,
        },
    );
    debug_assert_eq!(leaves.len(), 2);
    debug_assert_ne!(leaves[0].child, leaves[1].child);
    neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: super::support::epoch(2),
        content: super::support::id(70),
        manifest: super::support::id(71),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves: leaves.to_vec(),
        from: 10,
        until: 10,
        compiler_version: super::support::id(60),
        compiler_config: super::support::id(61),
        policy: super::support::id(40),
        authority: super::support::id(8),
        tests: vec![super::support::id(62)],
        known_loss: "compressed".to_string(),
        uncertainty: "not verified".to_string(),
        generation: None,
    }
}

const fn bounds() -> neural_stream_memory_ir_core::summary_zoom::zoom::Bounds {
    neural_stream_memory_ir_core::summary_zoom::zoom::Bounds {
        page_items_count: 1,
        page_bytes: 4,
        total_work_bytes: 2u64.saturating_mul(
            neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES,
        ),
    }
}

// r[verify summary_zoom.zoom.authorized_source_zoom]
#[test]
fn exact_manifest_pages_and_bounded_work() -> super::support::TestResult {
    let node = candidate();
    let first = neural_stream_memory_ir_core::summary_zoom::zoom::plan(&node, bounds(), None)
        .map_err(|_| "first page")?;
    assert_eq!(first.indices, [0]);
    assert_eq!(first.page_bytes, 4);
    assert_eq!(first.next_index, Some(1));
    assert_eq!(
        first.verification_work_bytes,
        2u64.saturating_mul(
            neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES
        )
    );
    let cursor = neural_stream_memory_ir_core::summary_zoom::zoom::Cursor {
        identity: super::support::id(91),
        next_index: 1,
        last_leaf: node.leaves[0].clone(),
    };
    let second =
        neural_stream_memory_ir_core::summary_zoom::zoom::plan(&node, bounds(), Some(&cursor))
            .map_err(|_| "second page")?;
    assert_eq!(second.indices, [1]);
    assert_eq!(second.next_index, None);
    let mut forged = cursor;
    forged.last_leaf = node.leaves[1].clone();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::zoom::plan(&node, bounds(), Some(&forged)),
        Err(neural_stream_memory_ir_core::summary_zoom::zoom::Error::Binding)
    );
    Ok(())
}

// r[verify summary_zoom.zoom.authorized_source_zoom]
#[test]
fn invalid_budget_and_omitted_manifest_fail_closed() {
    let node = candidate();
    let mut short = bounds();
    short.total_work_bytes = short.total_work_bytes.saturating_sub(1);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::zoom::plan(&node, short, None),
        Err(neural_stream_memory_ir_core::summary_zoom::zoom::Error::Bounds)
    );
    short = bounds();
    short.page_bytes = 3;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::zoom::plan(&node, short, None),
        Err(neural_stream_memory_ir_core::summary_zoom::zoom::Error::Bounds)
    );
    let mut omitted = node;
    omitted.children.pop();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::zoom::plan(&omitted, bounds(), None),
        Err(neural_stream_memory_ir_core::summary_zoom::zoom::Error::Binding)
    );
}

// The inspection port reads at most SOURCE_READ_LIMIT_BYTES of each leaf's
// source, so a leaf ending past that limit, on this page or a later one, is
// refused before planning; a leaf ending exactly at the limit is planned.
#[test]
fn leaves_ending_past_the_source_read_limit_are_refused() {
    use neural_stream_memory_ir_core::summary_zoom::zoom::{self, Error, SOURCE_READ_LIMIT_BYTES};

    let limit = SOURCE_READ_LIMIT_BYTES;
    let planned = |index: usize, start_bytes: u64, end_bytes: u64, limits: zoom::Bounds| {
        let mut node = candidate();
        node.leaves[index].start_bytes = start_bytes;
        node.leaves[index].end_bytes = end_bytes;
        zoom::plan(&node, limits, None).map(|plan| (plan.indices, plan.page_bytes, plan.next_index))
    };
    assert_eq!(
        planned(0, limit - 4, limit, bounds()),
        Ok((vec![0], 4, Some(1)))
    );
    assert_eq!(planned(0, limit, limit + 4, bounds()), Err(Error::Bounds));
    // A page large enough for a whole limit-sized span.
    let mut wide = bounds();
    wide.page_bytes = wide.total_work_bytes;
    assert_eq!(planned(0, 0, limit, wide), Ok((vec![0], limit, Some(1))));
    assert_eq!(planned(0, 0, limit + 1, wide), Err(Error::Bounds));
    // The second leaf is not on the first page but is still never readable.
    assert_eq!(planned(1, limit, limit + 4, bounds()), Err(Error::Bounds));
}

// Page bytes may equal total work, but cannot exceed the charged work budget.
#[test]
fn page_byte_budget_is_bounded_inclusively_by_total_work() {
    use neural_stream_memory_ir_core::summary_zoom::zoom::{self, Error};

    let node = candidate();
    let required_work = 2u64.saturating_mul(zoom::SOURCE_READ_LIMIT_BYTES);
    let mut exact = bounds();
    exact.page_bytes = required_work;
    exact.total_work_bytes = required_work;
    assert_eq!(
        zoom::plan(&node, exact, None).map(|plan| (plan.indices, plan.page_bytes)),
        Ok((vec![0], 4))
    );

    exact.page_bytes = required_work.saturating_add(1);
    assert_eq!(zoom::plan(&node, exact, None), Err(Error::Bounds));
}

// A page at its exact item limit must stop even when another span fits by bytes.
#[test]
fn page_stops_after_exactly_its_declared_item_count() {
    let mut node = candidate();
    let third = neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: super::support::id(13),
        source: super::support::id(33),
        start_bytes: 1,
        end_bytes: 5,
        chronology: 10,
    };
    node.children.push(third.child);
    node.leaves.push(third);
    let mut limits = bounds();
    limits.page_items_count = 2;
    limits.page_bytes = 12;
    limits.total_work_bytes = 3u64
        .saturating_mul(neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES);
    let page = neural_stream_memory_ir_core::summary_zoom::zoom::plan(&node, limits, None)
        .expect("two leaves fit exactly on the page");
    assert_eq!(page.indices, [0, 1]);
    assert_eq!(page.page_bytes, 8);
    assert_eq!(page.next_index, Some(2));
}

// A cursor at the manifest length is invalid, not merely an empty next page.
#[test]
fn cursor_at_manifest_end_is_a_binding_error() {
    let node = candidate();
    let cursor = neural_stream_memory_ir_core::summary_zoom::zoom::Cursor {
        identity: super::support::id(91),
        next_index: u16::try_from(node.leaves.len()).expect("fixture length fits u16"),
        last_leaf: node.leaves[1].clone(),
    };
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::zoom::plan(&node, bounds(), Some(&cursor)),
        Err(neural_stream_memory_ir_core::summary_zoom::zoom::Error::Binding)
    );
}
