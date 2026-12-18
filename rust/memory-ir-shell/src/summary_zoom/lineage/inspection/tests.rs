#[allow(dead_code)]
mod test_root {
    mod ingestion_support {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/ingestion/support/mod.rs"
        ));
    }

    mod support {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../memory-ir-core/tests/summary_zoom/support.rs"
        ));
    }

    mod lineage {
        pub(super) mod fixture {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/summary_zoom/lineage/fixture.rs"
            ));
        }

        pub(super) mod helpers {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/summary_zoom/lineage/helpers.rs"
            ));
        }

        fn committed_read_selection() -> fixture::TestResult<(
            super::ingestion_support::TestHost,
            neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection,
            neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection,
            neural_stream_memory_ir_query_core::query::Policy,
            neural_stream_memory_ir_contracts_core::ArtifactId,
        )> {
            let (mut host, request, source_request, policy, candidate) = fixture::sample()?;
            let artifact = request.command.artifact_id.clone();
            neural_stream_memory_ir_shell::summary_zoom::admit(
                &mut host,
                request,
                neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: source_request.clone(),
                    policy,
                },
                &candidate,
                neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            )
            .map_err(|_| "candidate admission")?;

            let mut source_request = source_request;
            source_request.authority.decision_identity = super::support::id(9);
            let node = helpers::node_selection(&source_request, policy, 22);
            Ok((
                host,
                node,
                neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                    request: source_request,
                    policy,
                },
                policy,
                artifact,
            ))
        }

        // Pins that a parent read cannot satisfy an exact child leaf expectation.
        #[test]
        fn child_inspection_propagates_expected_leaf_mismatch() -> fixture::TestResult<()> {
            let (mut host, node, source, _policy, artifact) = committed_read_selection()?;
            let expected_leaves = [];
            let expected_records = [];
            let graph_reads = host.graph_reads;
            let result = super::super::super::inspect_child(
                &mut host,
                node,
                source,
                &artifact,
                super::super::super::ExpectedChild {
                    leaves: &expected_leaves,
                    records: &expected_records,
                    spans: None,
                },
            );
            assert_eq!(
                format!("{:?}", result.expect_err("expected-child mismatch")),
                "Unavailable"
            );
            assert_eq!(
                host.graph_reads,
                graph_reads.saturating_add(1),
                "expected-child validation precedes authorization"
            );
            assert_eq!(host.content_reads, 1);
            Ok(())
        }

        // Pins missing canonical node bytes before any payload access.
        #[test]
        fn missing_node_record_returns_content_error() -> fixture::TestResult<()> {
            let (mut host, node, source, _policy, _) = committed_read_selection()?;
            let missing = neural_stream_memory_ir_contracts_core::ArtifactId::parse("missing-node")
                .map_err(|_| "missing artifact")?;
            let result = super::super::super::inspect_verified(
                &mut host,
                super::super::super::ReadSelection { node, source },
                &missing,
                None,
                |_| Ok(Vec::<u16>::new()),
            );
            assert_eq!(
                format!("{:?}", result.expect_err("missing node record")),
                "Content"
            );
            assert_eq!(host.content_reads, 0);
            Ok(())
        }

        // Pins epoch binding before an observed source can be trusted.
        #[test]
        fn source_epoch_mismatch_returns_binding_error() -> fixture::TestResult<()> {
            let (mut host, node, mut source, _policy, artifact) = committed_read_selection()?;
            source.request.epoch = super::support::epoch(22);
            let result = super::super::super::inspect_verified(
                &mut host,
                super::super::super::ReadSelection { node, source },
                &artifact,
                None,
                |_| Ok(Vec::<u16>::new()),
            );
            assert_eq!(
                format!("{:?}", result.expect_err("source epoch mismatch")),
                "Binding"
            );
            assert_eq!(host.content_reads, 1);
            Ok(())
        }
    }
}
