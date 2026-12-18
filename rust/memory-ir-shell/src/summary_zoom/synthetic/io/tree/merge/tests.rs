type Error = crate::summary_zoom::lineage::Error;

// A summary the hierarchy cannot read stays a coarse unavailable result; a
// host port or codec that failed while making it leaves the arm without its
// evidence and is reported as such, never as the same unavailable summary.
#[test]
fn host_port_and_codec_failures_are_not_unavailable_summaries() {
    let unreadable: [super::GenerationResult; 4] = [
        Ok(crate::summary_zoom::generation::Outcome::Unavailable),
        Err(Error::Unavailable),
        Err(Error::Binding),
        Err(Error::Lineage(
            neural_stream_memory_ir_core::summary_zoom::Failure::Children,
        )),
    ];
    for outcome in unreadable {
        assert_eq!(super::published(outcome).err(), Some(super::NOT_ADMITTED));
    }
    let failed: [super::GenerationResult; 5] = [
        Err(Error::Query(crate::query::OperationFailure::Receipt)),
        Err(Error::Admission(
            crate::ingestion::OperationFailure::ReceiptAdapter,
        )),
        Err(Error::Canonical(
            kamacite_core::PreservesCodecError::CollectionLimit {
                actual: 4097,
                limit: 4096,
            },
        )),
        Err(Error::Payload(
            crate::kamacite::error::Failure::SourceLengthUnsupported,
        )),
        Err(Error::Content),
    ];
    for outcome in failed {
        assert_eq!(
            super::published(outcome).err(),
            Some(super::GENERATION_FAULT)
        );
    }
}
