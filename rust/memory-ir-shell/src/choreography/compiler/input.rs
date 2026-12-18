struct TransferDraft<'a> {
    route: &'a neural_stream_memory_ir_core::choreography::MessageRoute,
    slot: u32,
    payload: u32,
    next: choregraph_choreography::ChoreographyNode,
}

pub(super) fn source_for(
    contract: &neural_stream_memory_ir_core::choreography::ProtocolContract,
) -> Result<choregraph_choreography::RoleChoreographySource, crate::choreography::ChoreographyFailure>
{
    let mut roles = Vec::with_capacity(contract.participants().len());
    for role in contract.participants() {
        roles.push(choregraph_choreography::RoleDeclaration {
            id: choregraph_choreography::RoleId(role_number(*role)),
            kind: choregraph_choreography::RoleKind::Native,
            span: span(role_number(*role)),
        });
    }
    let mut values = Vec::with_capacity(contract.routes().len());
    let mut protocol = choregraph_choreography::ChoreographyNode::End { span: span(90) };
    for (index, route) in contract.routes().iter().enumerate().rev() {
        let slot = u32::try_from(index.saturating_add(1))
            .map_err(|_error| crate::choreography::ChoreographyFailure::ProjectionMismatch)?;
        let payload = payload_number(contract.kind(), slot);
        values.push(choregraph_choreography::ValueDeclaration {
            id: choregraph_choreography::ValueId(slot),
            payload_tag: choregraph_choreography::PayloadTag(payload),
            initial_owner: choregraph_choreography::RoleId(role_number(route.from())),
            span: span(slot.saturating_add(40)),
        });
        protocol = transfer_node(TransferDraft {
            route,
            slot,
            payload,
            next: protocol,
        });
    }
    values.sort_unstable_by_key(|value| value.id);
    let mut non_claims = Vec::with_capacity(choregraph_choreography::REQUIRED_NON_CLAIMS.len());
    for claim in choregraph_choreography::REQUIRED_NON_CLAIMS {
        non_claims.push(String::from(claim));
    }
    debug_assert_eq!(roles.len(), contract.participants().len());
    debug_assert_eq!(values.len(), contract.routes().len());
    Ok(choregraph_choreography::RoleChoreographySource {
        schema: String::from(choregraph_choreography::ROLE_CHOREOGRAPHY_SCHEMA),
        limits: choregraph_choreography::ChoreographyLimits::reviewed(),
        imports: Vec::new(),
        roles,
        values,
        protocol,
        non_claims,
    })
}

fn transfer_node(input: TransferDraft<'_>) -> choregraph_choreography::ChoreographyNode {
    choregraph_choreography::ChoreographyNode::Transfer {
        from: choregraph_choreography::RoleId(role_number(input.route.from())),
        to: choregraph_choreography::RoleId(role_number(input.route.to())),
        label: choregraph_choreography::LabelId(message_number(input.route.kind())),
        payload_tag: choregraph_choreography::PayloadTag(input.payload),
        value: choregraph_choreography::ValueId(input.slot),
        next: Box::new(input.next),
        span: span(input.slot.saturating_add(50)),
    }
}

pub(super) fn validate_projected_roles(
    contract: &neural_stream_memory_ir_core::choreography::ProtocolContract,
    projected: &choregraph_choreography::ProjectedChoreography,
) -> Result<(), crate::choreography::ChoreographyFailure> {
    let mut expected = Vec::with_capacity(contract.participants().len());
    for role in contract.participants() {
        expected.push(role_number(*role));
    }
    let mut observed = Vec::with_capacity(projected.locals.locals.len());
    for local in &projected.locals.locals {
        observed.push(local.role.0);
    }
    expected.sort_unstable();
    observed.sort_unstable();
    if expected != observed {
        return Err(crate::choreography::ChoreographyFailure::ProjectionMismatch);
    }
    debug_assert_eq!(expected.len(), contract.participants().len());
    debug_assert_eq!(observed.len(), projected.locals.locals.len());
    Ok(())
}

const fn span(value: u32) -> choregraph_choreography::SourceSpan {
    choregraph_choreography::SourceSpan {
        start: value,
        end: value.saturating_add(1),
    }
}

const fn payload_number(
    kind: neural_stream_memory_ir_core::choreography::CriticalProtocol,
    slot: u32,
) -> u32 {
    kind_number(kind).saturating_mul(100).saturating_add(slot)
}

const fn kind_number(kind: neural_stream_memory_ir_core::choreography::CriticalProtocol) -> u32 {
    match kind {
        neural_stream_memory_ir_core::choreography::CriticalProtocol::MemoryPublication => 1,
        neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect => 2,
        neural_stream_memory_ir_core::choreography::CriticalProtocol::CandidatePromotion => 3,
        neural_stream_memory_ir_core::choreography::CriticalProtocol::EvidenceInvalidation => 4,
    }
}

const fn role_number(role: neural_stream_memory_ir_core::choreography::MemoryRole) -> u32 {
    match role {
        neural_stream_memory_ir_core::choreography::MemoryRole::Compiler => 1,
        neural_stream_memory_ir_core::choreography::MemoryRole::Authority => 2,
        neural_stream_memory_ir_core::choreography::MemoryRole::Repository => 3,
        neural_stream_memory_ir_core::choreography::MemoryRole::Publisher => 4,
        neural_stream_memory_ir_core::choreography::MemoryRole::Requester => 5,
        neural_stream_memory_ir_core::choreography::MemoryRole::Executor => 6,
        neural_stream_memory_ir_core::choreography::MemoryRole::Observer => 7,
        neural_stream_memory_ir_core::choreography::MemoryRole::Proposer => 8,
        neural_stream_memory_ir_core::choreography::MemoryRole::Evaluator => 9,
        neural_stream_memory_ir_core::choreography::MemoryRole::Promoter => 10,
        neural_stream_memory_ir_core::choreography::MemoryRole::Detector => 11,
    }
}

const fn message_number(kind: neural_stream_memory_ir_core::choreography::MessageKind) -> u32 {
    match kind {
        neural_stream_memory_ir_core::choreography::MessageKind::PublicationProposal => 1,
        neural_stream_memory_ir_core::choreography::MessageKind::PublicationDecision => 2,
        neural_stream_memory_ir_core::choreography::MessageKind::PublicationCommit => 3,
        neural_stream_memory_ir_core::choreography::MessageKind::PublicationReceipt => 4,
        neural_stream_memory_ir_core::choreography::MessageKind::ToolRequest => 5,
        neural_stream_memory_ir_core::choreography::MessageKind::ToolDecision => 6,
        neural_stream_memory_ir_core::choreography::MessageKind::ToolObservation => 7,
        neural_stream_memory_ir_core::choreography::MessageKind::ToolReceipt => 8,
        neural_stream_memory_ir_core::choreography::MessageKind::CandidateProposal => 9,
        neural_stream_memory_ir_core::choreography::MessageKind::CandidateEvaluation => 10,
        neural_stream_memory_ir_core::choreography::MessageKind::PromotionDecision => 11,
        neural_stream_memory_ir_core::choreography::MessageKind::PromotionReceipt => 12,
        neural_stream_memory_ir_core::choreography::MessageKind::InvalidationTrigger => 13,
        neural_stream_memory_ir_core::choreography::MessageKind::InvalidationPlan => 14,
        neural_stream_memory_ir_core::choreography::MessageKind::InvalidationDecision => 15,
        neural_stream_memory_ir_core::choreography::MessageKind::InvalidationReceipt => 16,
    }
}

#[cfg(test)]
mod tests {
    use super::{message_number, payload_number, role_number, source_for, span};
    use neural_stream_memory_ir_core::choreography::{
        CriticalProtocol, MessageTypeIdentity, OperationIdentity, ProjectionIdentity,
        ProtocolBindingDraft, ProtocolContract, ProtocolIdentity,
    };

    fn contract(kind: CriticalProtocol) -> ProtocolContract {
        ProtocolContract::new(
            kind,
            1,
            ProtocolBindingDraft {
                protocol: ProtocolIdentity::from_bytes([1; 32]),
                projection: ProjectionIdentity::from_bytes([2; 32]),
                messages: [
                    MessageTypeIdentity::from_bytes([3; 32]),
                    MessageTypeIdentity::from_bytes([4; 32]),
                    MessageTypeIdentity::from_bytes([5; 32]),
                    MessageTypeIdentity::from_bytes([6; 32]),
                ],
                protected_operation: OperationIdentity::from_bytes([4; 32]),
            },
        )
        .expect("nonzero fixture identities form a contract")
    }

    // Generated slot IDs, value order, payloads, and source spans are exact.
    #[test]
    fn input_slots_payloads_spans_and_value_order_are_exact() {
        let source = source_for(&contract(CriticalProtocol::MemoryPublication)).unwrap();
        assert_eq!(
            source
                .values
                .iter()
                .map(|value| value.id.0)
                .collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
        assert_eq!(
            source
                .values
                .iter()
                .map(|value| value.payload_tag.0)
                .collect::<Vec<_>>(),
            [101, 102, 103, 104]
        );
        assert_eq!(
            source
                .values
                .iter()
                .map(|value| (value.span.start, value.span.end))
                .collect::<Vec<_>>(),
            [(41, 42), (42, 43), (43, 44), (44, 45)]
        );
        assert_eq!((span(90).start, span(90).end), (90, 91));
        assert_eq!(
            (span(u32::MAX).start, span(u32::MAX).end),
            (u32::MAX, u32::MAX)
        );
        assert_eq!(
            [
                payload_number(CriticalProtocol::MemoryPublication, 1),
                payload_number(CriticalProtocol::ToolEffect, 1),
                payload_number(CriticalProtocol::CandidatePromotion, 1),
                payload_number(CriticalProtocol::EvidenceInvalidation, 1),
            ],
            [101, 201, 301, 401]
        );
    }

    // Every role and message kind retains its stable numeric input mapping.
    #[test]
    fn role_and_message_number_mappings_cover_every_variant() {
        use neural_stream_memory_ir_core::choreography::{MemoryRole as R, MessageKind as M};
        assert_eq!(
            [
                R::Compiler,
                R::Authority,
                R::Repository,
                R::Publisher,
                R::Requester,
                R::Executor,
                R::Observer,
                R::Proposer,
                R::Evaluator,
                R::Promoter,
                R::Detector
            ]
            .map(role_number),
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
        );
        assert_eq!(
            [
                M::PublicationProposal,
                M::PublicationDecision,
                M::PublicationCommit,
                M::PublicationReceipt,
                M::ToolRequest,
                M::ToolDecision,
                M::ToolObservation,
                M::ToolReceipt,
                M::CandidateProposal,
                M::CandidateEvaluation,
                M::PromotionDecision,
                M::PromotionReceipt,
                M::InvalidationTrigger,
                M::InvalidationPlan,
                M::InvalidationDecision,
                M::InvalidationReceipt
            ]
            .map(message_number),
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
        );
    }

    // Generated transfer nodes retain every route's role, message, payload, and span.
    #[test]
    fn generated_transfer_nodes_preserve_each_kind_role_and_message_mapping() {
        use choregraph_choreography::ChoreographyNode;
        use neural_stream_memory_ir_core::choreography::{
            CriticalProtocol as K, MemoryRole as R, MessageKind as M,
        };
        let cases = [
            (
                K::MemoryPublication,
                [
                    (R::Compiler, R::Authority, M::PublicationProposal),
                    (R::Authority, R::Repository, M::PublicationDecision),
                    (R::Repository, R::Publisher, M::PublicationCommit),
                    (R::Publisher, R::Compiler, M::PublicationReceipt),
                ],
            ),
            (
                K::ToolEffect,
                [
                    (R::Requester, R::Authority, M::ToolRequest),
                    (R::Authority, R::Executor, M::ToolDecision),
                    (R::Executor, R::Observer, M::ToolObservation),
                    (R::Observer, R::Requester, M::ToolReceipt),
                ],
            ),
            (
                K::CandidatePromotion,
                [
                    (R::Proposer, R::Evaluator, M::CandidateProposal),
                    (R::Evaluator, R::Authority, M::CandidateEvaluation),
                    (R::Authority, R::Promoter, M::PromotionDecision),
                    (R::Promoter, R::Proposer, M::PromotionReceipt),
                ],
            ),
            (
                K::EvidenceInvalidation,
                [
                    (R::Detector, R::Repository, M::InvalidationTrigger),
                    (R::Repository, R::Authority, M::InvalidationPlan),
                    (R::Authority, R::Compiler, M::InvalidationDecision),
                    (R::Compiler, R::Detector, M::InvalidationReceipt),
                ],
            ),
        ];
        for (kind, expected) in cases {
            let source = source_for(&contract(kind)).unwrap();
            let mut node = &source.protocol;
            for (index, (from, to, message)) in expected.into_iter().enumerate() {
                let ChoreographyNode::Transfer {
                    from: actual_from,
                    to: actual_to,
                    label,
                    payload_tag,
                    value,
                    span: actual_span,
                    next,
                } = node
                else {
                    panic!("expected transfer at route {index}");
                };
                assert_eq!(
                    (actual_from.0, actual_to.0, label.0),
                    (role_number(from), role_number(to), message_number(message))
                );
                assert_eq!(
                    (payload_tag.0, value.0),
                    (payload_number(kind, index as u32 + 1), index as u32 + 1)
                );
                assert_eq!(
                    (actual_span.start, actual_span.end),
                    (index as u32 + 51, index as u32 + 52)
                );
                node = next;
            }
            assert!(
                matches!(node, ChoreographyNode::End { span: end } if (end.start, end.end) == (90, 91))
            );
        }
    }
}
