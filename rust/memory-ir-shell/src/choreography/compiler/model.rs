/// Admitted Choregraph source revision.
pub const CHOREGRAPH_REVISION: &str = "b3e08e19750f53bdbcae970cdf58a47a791ed20b";
/// Trellis revision pinned by the admitted Choregraph package.
pub const TRELLIS_REVISION: &str = "d65974b14978e1a44b0f5067beb9ef6d83317dc8";
/// OnixResearch owner grant recorded for this consumer.
pub const OWNER_GRANT: &str = "onixresearch-owner-authorized-use.v1";
pub(super) const ANIMUS_REVISION: &str = "4f08f89d652a6e6c83b2a41fd9d3c7651daf5d68";
pub(super) const PROTOCOL_VERSION: u16 = 1;

/// Bounded observed facts from one Choregraph projection.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ProjectionObservation {
    /// Critical protocol family.
    pub protocol: &'static str,
    /// Choregraph source revision.
    pub choregraph_revision: &'static str,
    /// Choregraph-owned Trellis revision.
    pub trellis_revision: &'static str,
    /// Exact source artifact identity.
    pub source_identity: String,
    /// Exact global protocol artifact identity.
    pub global_identity: String,
    /// Exact complete local-set identity.
    pub local_set_identity: String,
    /// Exact projection receipt identity.
    pub receipt_identity: String,
    /// Exact local artifact identities.
    pub local_identities: Vec<String>,
    /// Exact Kamacite message-type identities in route order.
    pub message_type_identities: Vec<String>,
    /// Exact Kamacite protected-operation identity.
    pub protected_operation_identity: String,
    /// Number of projected local protocols.
    pub local_count: usize,
    /// Total bytes in the observed canonical artifact bundle.
    pub canonical_bytes: usize,
    /// Whether packed Preserves bytes own artifact identity.
    pub is_canonical_preserves: bool,
    /// Whether projection data grants effect authority.
    pub has_effect_authority: bool,
}

/// Consumer-owned protocol contract plus Choregraph local quotations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompiledProtocol {
    pub(super) contract: neural_stream_memory_ir_core::choreography::ProtocolContract,
    pub(super) quotations: Vec<crate::choreography::TypedLocalQuotation>,
    pub(super) observation: ProjectionObservation,
}

impl CompiledProtocol {
    /// Return the consumer-owned runtime contract.
    #[must_use]
    pub const fn contract(&self) -> &neural_stream_memory_ir_core::choreography::ProtocolContract {
        &self.contract
    }

    /// Return typed local quotations in normalized role order.
    #[must_use]
    pub fn quotations(&self) -> &[crate::choreography::TypedLocalQuotation] {
        self.quotations.as_slice()
    }

    /// Return bounded observed projection facts.
    #[must_use]
    pub const fn observation(&self) -> &ProjectionObservation {
        &self.observation
    }
}

#[cfg(test)]
mod tests {
    // Compiled protocol contracts expose version one.
    #[test]
    fn compiler_protocol_version_is_pinned_to_one() {
        let compiled = crate::choreography::compile_protocol(
            neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
        )
        .expect("the fixed protocol must compile");
        assert_eq!(compiled.contract().version(), 1);
    }
}
