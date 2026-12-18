struct TransferDraft {
    from: u32,
    to: u32,
    label: u32,
    payload: u32,
    value: u32,
}

struct ValueDraft {
    id: u32,
    payload: u32,
    owner: u32,
}

pub(super) fn rows(
    protocols: &[super::ProtocolRow],
    is_deterministic: bool,
) -> Vec<super::ControlRow> {
    vec![
        super::ControlRow {
            name: "four-protocol-determinism",
            is_passed: is_deterministic,
        },
        super::ControlRow {
            name: "complete-local-sets",
            is_passed: protocols
                .iter()
                .all(|row| row.projection.local_count == 4 && row.quotations.len() == 4),
        },
        super::ControlRow {
            name: "projectable-choice-admitted",
            is_passed: is_projectable_choice_admitted(),
        },
        super::ControlRow {
            name: "projection-has-no-effect-authority",
            is_passed: protocols.iter().all(|row| {
                !row.projection.has_effect_authority
                    && row
                        .quotations
                        .iter()
                        .all(|local| !local.has_effect_authority)
            }),
        },
        super::ControlRow {
            name: "undeclared-role-rejected",
            is_passed: is_undeclared_role_rejected(),
        },
        super::ControlRow {
            name: "hidden-choice-rejected",
            is_passed: is_hidden_choice_rejected(),
        },
    ]
}

fn is_projectable_choice_admitted() -> bool {
    let protocol = choregraph_choreography::ChoreographyNode::Choice {
        decider: choregraph_choreography::RoleId(1),
        branches: vec![
            choregraph_choreography::ChoiceBranch {
                label: choregraph_choreography::LabelId(1),
                body: communication(1),
                span: span(2),
            },
            choregraph_choreography::ChoiceBranch {
                label: choregraph_choreography::LabelId(2),
                body: communication(2),
                span: span(3),
            },
        ],
        span: span(1),
    };
    let candidate = source(
        vec![native_role(1), native_role(2), native_role(3)],
        Vec::new(),
        protocol,
    );
    debug_assert_eq!(candidate.roles.len(), 3);
    debug_assert!(candidate.values.is_empty());
    choregraph_choreography::admit_source(candidate).is_ok()
}

fn communication(label: u32) -> choregraph_choreography::ChoreographyNode {
    choregraph_choreography::ChoreographyNode::Communication {
        from: choregraph_choreography::RoleId(1),
        to: choregraph_choreography::RoleId(2),
        label: choregraph_choreography::LabelId(label),
        payload_tag: choregraph_choreography::PayloadTag(label),
        next: Box::new(end()),
        span: span(label.saturating_add(30)),
    }
}

fn is_undeclared_role_rejected() -> bool {
    let candidate = source(
        vec![native_role(1)],
        Vec::new(),
        choregraph_choreography::ChoreographyNode::Communication {
            from: choregraph_choreography::RoleId(1),
            to: choregraph_choreography::RoleId(2),
            label: choregraph_choreography::LabelId(1),
            payload_tag: choregraph_choreography::PayloadTag(1),
            next: Box::new(end()),
            span: span(1),
        },
    );
    choregraph_choreography::admit_source(candidate).is_err()
}

pub(super) fn is_hidden_choice_rejected() -> bool {
    let protocol = choregraph_choreography::ChoreographyNode::Choice {
        decider: choregraph_choreography::RoleId(1),
        branches: vec![
            choregraph_choreography::ChoiceBranch {
                label: choregraph_choreography::LabelId(1),
                body: transfer(TransferDraft {
                    from: 2,
                    to: 3,
                    label: 1,
                    payload: 1,
                    value: 1,
                }),
                span: span(2),
            },
            choregraph_choreography::ChoiceBranch {
                label: choregraph_choreography::LabelId(2),
                body: transfer(TransferDraft {
                    from: 3,
                    to: 2,
                    label: 2,
                    payload: 2,
                    value: 2,
                }),
                span: span(3),
            },
        ],
        span: span(1),
    };
    let candidate = source(
        vec![native_role(1), native_role(2), native_role(3)],
        vec![
            value(ValueDraft {
                id: 1,
                payload: 1,
                owner: 2,
            }),
            value(ValueDraft {
                id: 2,
                payload: 2,
                owner: 3,
            }),
        ],
        protocol,
    );
    debug_assert_eq!(candidate.roles.len(), 3);
    debug_assert_eq!(candidate.values.len(), 2);
    choregraph_choreography::admit_source(candidate)
        .err()
        .is_some_and(|issues| {
            issues.first().is_some_and(|issue| {
                issue.code == choregraph_choreography::DiagnosticCode::TrellisProjectionRejected
            })
        })
}

fn source(
    roles: Vec<choregraph_choreography::RoleDeclaration>,
    values: Vec<choregraph_choreography::ValueDeclaration>,
    protocol: choregraph_choreography::ChoreographyNode,
) -> choregraph_choreography::RoleChoreographySource {
    let mut non_claims = Vec::with_capacity(choregraph_choreography::REQUIRED_NON_CLAIMS.len());
    for claim in choregraph_choreography::REQUIRED_NON_CLAIMS {
        non_claims.push(String::from(claim));
    }
    choregraph_choreography::RoleChoreographySource {
        schema: String::from(choregraph_choreography::ROLE_CHOREOGRAPHY_SCHEMA),
        limits: choregraph_choreography::ChoreographyLimits::reviewed(),
        imports: Vec::new(),
        roles,
        values,
        protocol,
        non_claims,
    }
}

const fn native_role(value: u32) -> choregraph_choreography::RoleDeclaration {
    choregraph_choreography::RoleDeclaration {
        id: choregraph_choreography::RoleId(value),
        kind: choregraph_choreography::RoleKind::Native,
        span: span(value),
    }
}

const fn value(draft: ValueDraft) -> choregraph_choreography::ValueDeclaration {
    choregraph_choreography::ValueDeclaration {
        id: choregraph_choreography::ValueId(draft.id),
        payload_tag: choregraph_choreography::PayloadTag(draft.payload),
        initial_owner: choregraph_choreography::RoleId(draft.owner),
        span: span(draft.id.saturating_add(10)),
    }
}

fn transfer(draft: TransferDraft) -> choregraph_choreography::ChoreographyNode {
    choregraph_choreography::ChoreographyNode::Transfer {
        from: choregraph_choreography::RoleId(draft.from),
        to: choregraph_choreography::RoleId(draft.to),
        label: choregraph_choreography::LabelId(draft.label),
        payload_tag: choregraph_choreography::PayloadTag(draft.payload),
        value: choregraph_choreography::ValueId(draft.value),
        next: Box::new(end()),
        span: span(draft.label.saturating_add(20)),
    }
}

fn end() -> choregraph_choreography::ChoreographyNode {
    choregraph_choreography::ChoreographyNode::End { span: span(99) }
}

const fn span(value: u32) -> choregraph_choreography::SourceSpan {
    choregraph_choreography::SourceSpan {
        start: value,
        end: value.saturating_add(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Generated source spans use saturating addition at the integer boundary.
    #[test]
    fn generated_spans_use_saturating_addition() {
        let communicated = communication(u32::MAX);
        let communication_span = match communicated {
            choregraph_choreography::ChoreographyNode::Communication { span, .. } => span,
            _ => unreachable!(),
        };
        assert_eq!(communication_span.start, u32::MAX);
        assert_eq!(communication_span.end, u32::MAX);

        let declared_value = value(ValueDraft {
            id: u32::MAX,
            payload: 1,
            owner: 2,
        });
        assert_eq!(declared_value.span.start, u32::MAX);
        assert_eq!(declared_value.span.end, u32::MAX);

        let transferred = transfer(TransferDraft {
            from: 1,
            to: 2,
            label: u32::MAX,
            payload: 1,
            value: 1,
        });
        let transfer_span = match transferred {
            choregraph_choreography::ChoreographyNode::Transfer { span, .. } => span,
            _ => unreachable!(),
        };
        assert_eq!(transfer_span.start, u32::MAX);
        assert_eq!(transfer_span.end, u32::MAX);
    }

    // The exclusive end of a source span saturates instead of wrapping or shrinking.
    #[test]
    fn explicit_span_end_saturates_at_u32_max() {
        let generated = span(u32::MAX);
        assert_eq!(generated.start, u32::MAX);
        assert_eq!(generated.end, u32::MAX);
    }

    // Complete local sets require both the projected and quotation counts.
    #[test]
    fn complete_local_sets_requires_both_projection_count_and_quotation_count() {
        let report = crate::choreography::campaign::evaluate().unwrap();
        let baseline = report.protocols[0].clone();
        let mut missing_projected_local = baseline.clone();
        missing_projected_local.projection.local_count = 3;
        let observed = rows(&[missing_projected_local], true);
        assert_eq!(observed[1].name, "complete-local-sets");
        assert!(!observed[1].is_passed);

        let mut missing_quotation = baseline;
        assert!(missing_quotation.quotations.pop().is_some());
        let observed = rows(&[missing_quotation], true);
        assert_eq!(observed[1].name, "complete-local-sets");
        assert!(!observed[1].is_passed);
    }
}
