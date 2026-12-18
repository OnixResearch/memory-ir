type AuditGrant = neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant;
type Authority = neural_stream_memory_ir_core::summary_zoom::storage::Authority;
type Decision = neural_stream_memory_ir_core::summary_zoom::storage::Decision;
type Item = neural_stream_memory_ir_core::summary_zoom::storage::Item;
type Retention = neural_stream_memory_ir_core::summary_zoom::storage::Retention;
type Rights = neural_stream_memory_ir_core::summary_zoom::storage::Rights;
type Sensitivity = neural_stream_memory_ir_core::summary_zoom::storage::Sensitivity;
type Status = neural_stream_memory_ir_core::summary_zoom::storage::Status;

fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

fn source() -> Item {
    Item {
        content_identity: id(4),
        review_identity: id(5),
        rights: Rights::Synthetic,
        status: Status::SourceCurrent,
        sensitivity: Sensitivity::Public,
        is_purge_eligible: false,
        is_use_reviewed: true,
        recorded: Retention::Allowed,
        current: Retention::Allowed,
    }
}

fn candidate() -> Item {
    Item {
        content_identity: id(8),
        review_identity: id(10),
        rights: Rights::Cleared,
        status: Status::DerivedCurrent,
        ..source()
    }
}

fn manifest() -> Item {
    Item {
        content_identity: id(9),
        review_identity: id(11),
        status: Status::DerivedCurrent,
        ..source()
    }
}

fn authority() -> Authority {
    Authority {
        decision_identity: id(6),
        policy_identity: id(7),
        observed_at: 100,
        valid_until: 200,
        current_time: 110,
        is_current: true,
        can_store: true,
        can_export: true,
        can_audit: true,
    }
}

/// One source followed by its separate candidate and input-bearing manifest.
fn cohort(items: &[Item; 3], grant: Authority) -> Decision {
    neural_stream_memory_ir_core::summary_zoom::storage::decide(&items[..1], &items[1..], grant)
}

fn scoped_audit(item: &Item, grant: &AuditGrant, authority: Authority) -> bool {
    neural_stream_memory_ir_core::summary_zoom::storage::audit_allowed(
        core::slice::from_ref(item),
        core::slice::from_ref(grant),
        authority,
    )
}

// r[verify summary_zoom.storage.synthetic_cohort_is_committed]
#[test]
fn independently_reviewed_source_candidate_and_manifest_control_export() {
    let approved = [source(), candidate(), manifest()];
    assert_ne!(approved[0].content_identity, approved[1].content_identity);
    assert_ne!(approved[1].content_identity, approved[2].content_identity);
    assert_eq!(cohort(&approved, authority()), Decision::TrackApproved);
    for index in 0..approved.len() {
        let mut items = approved;
        items[index].rights = Rights::Unknown;
        assert_eq!(cohort(&items, authority()), Decision::Denied);
    }
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::storage::decide(
            &[],
            &approved[1..],
            authority()
        ),
        Decision::Denied
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::storage::decide(
            &approved[..1],
            &[],
            authority()
        ),
        Decision::Denied
    );
}

// r[verify summary_zoom.storage.restricted_summary_enters_a_tracked_fixture]
#[test]
fn inherited_sensitivity_blocks_public_derivatives_and_git() {
    let approved = [source(), candidate(), manifest()];
    for sensitivity in [Sensitivity::Internal, Sensitivity::Restricted] {
        let mut items = approved;
        items[0].sensitivity = sensitivity;
        assert_eq!(cohort(&items, authority()), Decision::Denied);
        for index in 1..items.len() {
            let mut derived = approved;
            derived[index].sensitivity = sensitivity;
            assert_eq!(cohort(&derived, authority()), Decision::GovernedOnly);
        }
    }
}

#[test]
fn inherited_and_derivative_purge_eligibility_deny_git() {
    let approved = [source(), candidate(), manifest()];
    for index in 0..approved.len() {
        let mut items = approved;
        items[index].is_purge_eligible = true;
        let expected = if index == 0 {
            Decision::Denied
        } else {
            Decision::GovernedOnly
        };
        assert_eq!(cohort(&items, authority()), expected);
    }
    let mut all_purge = approved;
    for item in &mut all_purge {
        item.is_purge_eligible = true;
    }
    assert_eq!(cohort(&all_purge, authority()), Decision::GovernedOnly);
    assert_eq!(
        cohort(
            &approved,
            Authority {
                can_export: false,
                ..authority()
            }
        ),
        Decision::GovernedOnly
    );
}

#[test]
fn revoked_authority_and_status_deny_placement() {
    let approved = [source(), candidate(), manifest()];
    for denied in [
        Authority {
            is_current: false,
            ..authority()
        },
        Authority {
            can_store: false,
            ..authority()
        },
        Authority {
            can_audit: false,
            ..authority()
        },
        Authority {
            current_time: 200,
            ..authority()
        },
    ] {
        assert_eq!(cohort(&approved, denied), Decision::Denied);
    }
    for index in 0..approved.len() {
        let mut items = approved;
        items[index].status = Status::Disabled;
        assert_eq!(cohort(&items, authority()), Decision::Denied);
    }
    let mut unknown = approved;
    unknown[2].status = Status::Unknown;
    assert_eq!(cohort(&unknown, authority()), Decision::Denied);
}

#[test]
fn recorded_and_current_retention_apply_independently_to_all_three_streams() {
    let approved = [source(), candidate(), manifest()];
    assert_eq!(cohort(&approved, authority()), Decision::TrackApproved);
    for retention in [
        Retention::Unknown,
        Retention::Redacted,
        Retention::Withdrawn,
        Retention::Purged,
    ] {
        for index in 0..approved.len() {
            for is_current in [false, true] {
                let mut items = approved;
                if is_current {
                    items[index].current = retention;
                } else {
                    items[index].recorded = retention;
                }
                assert_eq!(cohort(&items, authority()), Decision::Denied);
            }
        }
    }
}

#[test]
fn withdrawn_and_purged_bytes_remain_visible_to_scoped_audit_only() {
    let original = source();
    let audit = AuditGrant {
        content_identity: original.content_identity,
        review_identity: original.review_identity,
        policy_identity: authority().policy_identity,
        decision_identity: authority().decision_identity,
    };
    for (retention, status) in [
        (Retention::Withdrawn, Status::Disabled),
        (Retention::Purged, Status::Unknown),
    ] {
        let item = Item {
            current: retention,
            status,
            ..original
        };
        assert_eq!(
            cohort(&[item, candidate(), manifest()], authority()),
            Decision::Denied
        );
        assert!(scoped_audit(&item, &audit, authority()));
    }
    let withdrawn = Item {
        current: Retention::Withdrawn,
        status: Status::Disabled,
        ..original
    };
    let no_write = Authority {
        can_store: false,
        ..authority()
    };
    assert!(scoped_audit(&withdrawn, &audit, no_write));
    assert_eq!(
        cohort(&[withdrawn, candidate(), manifest()], no_write),
        Decision::Denied
    );
    for revoked in [
        Authority {
            can_audit: false,
            ..authority()
        },
        Authority {
            current_time: 200,
            ..authority()
        },
    ] {
        assert!(!scoped_audit(&withdrawn, &audit, revoked));
    }
    let wrong_policy = AuditGrant {
        policy_identity: id(250),
        ..audit
    };
    assert!(!scoped_audit(&withdrawn, &wrong_policy, authority()));
}

// Scoped audit requires nonzero authority identities and an observation no later than now.
#[test]
fn scoped_audit_authority_is_bound_to_nonzero_current_facts() {
    let item = source();
    let grant = AuditGrant {
        content_identity: item.content_identity,
        review_identity: item.review_identity,
        policy_identity: authority().policy_identity,
        decision_identity: authority().decision_identity,
    };

    let zero_decision = Authority {
        decision_identity: id(0),
        ..authority()
    };
    let zero_decision_grant = AuditGrant {
        decision_identity: id(0),
        ..grant
    };
    assert!(!scoped_audit(&item, &zero_decision_grant, zero_decision));

    let zero_policy = Authority {
        policy_identity: id(0),
        ..authority()
    };
    let zero_policy_grant = AuditGrant {
        policy_identity: id(0),
        ..grant
    };
    assert!(!scoped_audit(&item, &zero_policy_grant, zero_policy));

    let future_observation = Authority {
        observed_at: 111,
        ..authority()
    };
    assert!(!scoped_audit(&item, &grant, future_observation));

    let observed_at_now = Authority {
        observed_at: authority().current_time,
        ..authority()
    };
    assert!(scoped_audit(&item, &grant, observed_at_now));
}

// A reviewed placement item must carry both non-absent byte and review identities.
#[test]
fn placement_rejects_absent_item_content_and_review_identities() {
    let approved = [source(), candidate(), manifest()];

    let mut absent_content = approved;
    absent_content[0].content_identity = id(0);
    assert_eq!(cohort(&absent_content, authority()), Decision::Denied);

    let mut absent_review = approved;
    absent_review[0].review_identity = id(0);
    assert_eq!(cohort(&absent_review, authority()), Decision::Denied);
}

// An audit over no items and no grants is vacuous, and a grant list of another
// length cannot cover the inventory.
#[test]
fn empty_or_short_audit_inventories_are_refused() {
    let original = source();
    let audit = AuditGrant {
        content_identity: original.content_identity,
        review_identity: original.review_identity,
        policy_identity: authority().policy_identity,
        decision_identity: authority().decision_identity,
    };
    assert!(
        !neural_stream_memory_ir_core::summary_zoom::storage::audit_allowed(&[], &[], authority())
    );
    assert!(
        !neural_stream_memory_ir_core::summary_zoom::storage::audit_allowed(
            core::slice::from_ref(&original),
            &[],
            authority()
        )
    );
    assert!(
        !neural_stream_memory_ir_core::summary_zoom::storage::audit_allowed(
            &[],
            core::slice::from_ref(&audit),
            authority()
        )
    );
    assert!(
        neural_stream_memory_ir_core::summary_zoom::storage::audit_allowed(
            core::slice::from_ref(&original),
            core::slice::from_ref(&audit),
            authority()
        )
    );
}

// Use review is independent of rights, retention and status: an item whose use was
// never reviewed cannot be placed. Scoped metadata audit still accounts for it.
#[test]
fn unreviewed_use_denies_placement() {
    let approved = [source(), candidate(), manifest()];
    for index in 0..approved.len() {
        let mut items = approved;
        items[index].is_use_reviewed = false;
        assert_eq!(cohort(&items, authority()), Decision::Denied);
    }
}
