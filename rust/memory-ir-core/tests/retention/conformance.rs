use neural_stream_memory_ir_contracts_core::{
    ArtifactId, ArtifactKind, ArtifactStatus, ContentIdentity,
};
use neural_stream_memory_ir_core::retention::{
    decide, AuthorityFacts, Decision, DeletionState, Denial, Dependent, DependentState, Derivative,
    DerivativeDisposition, DerivativeState, Error, Hold, HoldRelease, LocationClass,
    LocationInventory, Policy, Purpose, Request, Schedule, Scope, SensitivityClass,
};

type TestResult = Result<(), &'static str>;

const fn identity(byte: u8) -> ContentIdentity {
    ContentIdentity::from_digest([byte; 32])
}

fn artifact() -> Result<ArtifactId, &'static str> {
    ArtifactId::parse("evidence-1").map_err(|_error| "artifact identity must validate")
}

const fn policy() -> Policy {
    Policy {
        policy_identity: identity(40),
        requires_redaction: true,
        withdraw_on_expiry: false,
        allows_unresolved_remediation: false,
        max_locations: 4,
        max_dependents: 4,
        max_derivatives: 4,
        max_holds: 4,
    }
}

const fn authority() -> AuthorityFacts {
    AuthorityFacts {
        decision_identity: identity(50),
        can_purge: true,
        can_release_hold: true,
        observed_at: 100,
        valid_until: 300,
    }
}

fn location(class: LocationClass, byte: u8, observed: bool) -> LocationInventory {
    LocationInventory {
        class,
        location_identity: identity(byte),
        content_identity: identity(3),
        observed,
    }
}

fn request() -> Result<Request, &'static str> {
    Ok(Request {
        artifact_id: artifact()?,
        kind: ArtifactKind::Evidence,
        status: ArtifactStatus::Active,
        content_identity: identity(3),
        sensitivity: SensitivityClass::Public,
        purpose: Some(Purpose {
            label: "reviewed-retention".to_owned(),
        }),
        schedule: Schedule {
            expires_at: Some(200),
        },
        current_time: Some(250),
        holds: Vec::new(),
        release: None,
        locations: vec![
            location(LocationClass::Primary, 10, true),
            location(LocationClass::Cache, 11, true),
        ],
        inventory_complete: true,
        required_copies: vec![identity(3)],
        dependents: Vec::new(),
        derivatives: Vec::new(),
        authority: Some(authority()),
        policy: policy(),
        scope: Scope::Whole,
        lineage_identity: None,
    })
}

fn hold(byte: u8) -> Hold {
    Hold {
        hold_identity: identity(byte),
        basis: "reviewed-hold".to_owned(),
    }
}

#[test]
fn missing_purpose_or_clock_denies_before_any_plan() -> TestResult {
    let mut purpose = request()?;
    purpose.purpose = None;
    let mut clock = request()?;
    clock.current_time = None;
    assert_eq!(
        decide(&purpose).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::MissingPurpose)
    );
    assert_eq!(
        decide(&clock).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::MissingClock)
    );
    Ok(())
}

#[test]
fn unexpired_schedule_and_active_hold_retain_the_payload() -> TestResult {
    let mut unexpired = request()?;
    unexpired.current_time = Some(199);
    assert_eq!(
        decide(&unexpired).map_err(|_error| "request must validate")?,
        Decision::Retain
    );

    let mut held = request()?;
    held.holds.push(hold(60));
    assert_eq!(
        decide(&held).map_err(|_error| "request must validate")?,
        Decision::Retain
    );

    let mut unknown_release = request()?;
    unknown_release.release = Some(HoldRelease {
        hold_identity: identity(61),
        authority: authority(),
    });
    assert_eq!(
        decide(&unknown_release).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::UnknownHold)
    );
    Ok(())
}

#[test]
fn detected_secret_is_redacted_with_recorded_information_loss() -> TestResult {
    let mut secret = request()?;
    secret.current_time = Some(150);
    secret.sensitivity = SensitivityClass::SecretDetected {
        detector: identity(70),
    };
    let Decision::Redact(plan) = decide(&secret).map_err(|_error| "request must validate")? else {
        return Err("a detected secret must be redacted");
    };
    assert!(plan.information_loss);
    assert!(plan.requires_admission);
    assert_eq!(plan.source_content_identity, secret.content_identity);
    assert_eq!(plan.tombstone.content_identity, secret.content_identity);
    assert_eq!(
        plan.tombstone.authority_decision, None,
        "redaction is not an authority-gated purge"
    );
    Ok(())
}

#[test]
fn expiry_either_withdraws_or_purges_through_current_authority() -> TestResult {
    let mut withdraw = request()?;
    withdraw.policy.withdraw_on_expiry = true;
    let Decision::Withdraw(plan) = decide(&withdraw).map_err(|_error| "request must validate")?
    else {
        return Err("policy requires withdrawal on expiry");
    };
    assert_eq!(plan.next_status, ArtifactStatus::Retracted);

    let Decision::PurgePlan(plan) =
        decide(&request()?).map_err(|_error| "request must validate")?
    else {
        return Err("expired payload must plan a purge");
    };
    assert_eq!(plan.state, DeletionState::Purged);
    assert_eq!(plan.authority_decision, Some(identity(50)));
    assert!(plan.is_inventory_complete);
    assert!(plan.tombstone.is_some());

    let mut missing = request()?;
    missing.authority = None;
    let mut expired_authority = request()?;
    expired_authority.authority = Some(AuthorityFacts {
        valid_until: 200,
        ..authority()
    });
    let mut denied = request()?;
    denied.authority = Some(AuthorityFacts {
        can_purge: false,
        ..authority()
    });
    assert_eq!(
        decide(&missing).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::MissingAuthority)
    );
    assert_eq!(
        decide(&expired_authority).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::AuthorityExpired)
    );
    assert_eq!(
        decide(&denied).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::AuthorityDenied)
    );
    Ok(())
}

#[test]
fn released_hold_no_longer_blocks_the_purge() -> TestResult {
    let mut request = request()?;
    request.holds.push(hold(60));
    request.release = Some(HoldRelease {
        hold_identity: identity(60),
        authority: authority(),
    });
    let Decision::PurgePlan(plan) = decide(&request).map_err(|_error| "request must validate")?
    else {
        return Err("a released hold must not retain the payload");
    };
    assert_eq!(plan.released_holds, vec![identity(60)]);
    Ok(())
}

#[test]
fn cache_scope_evicts_only_cache_copies() -> TestResult {
    let mut request = request()?;
    request.scope = Scope::CacheOnly;
    let Decision::PurgePlan(plan) = decide(&request).map_err(|_error| "request must validate")?
    else {
        return Err("cache scope must plan eviction");
    };
    assert_eq!(plan.state, DeletionState::Evicted);
    assert_eq!(plan.locations.len(), 1);
    assert_eq!(plan.locations[0].class, LocationClass::Cache);
    assert!(plan.tombstone.is_none());

    let mut unobserved_cache = request.clone();
    unobserved_cache
        .locations
        .iter_mut()
        .find(|location| location.class == LocationClass::Cache)
        .expect("cache location")
        .observed = false;
    let Decision::PurgePlan(plan) =
        decide(&unobserved_cache).map_err(|_error| "request must validate")?
    else {
        return Err("cache scope must plan eviction");
    };
    assert!(!plan.is_inventory_complete);

    // The caller declared that the enumeration itself is not known complete, so
    // no plan may claim complete inventory.
    let mut partial = request.clone();
    partial.inventory_complete = false;
    let Decision::PurgePlan(plan) = decide(&partial).map_err(|_error| "request must validate")?
    else {
        return Err("cache scope must plan eviction");
    };
    assert!(!plan.is_inventory_complete);
    Ok(())
}

#[test]
fn unresolved_dependents_and_derivatives_block_the_purge() -> TestResult {
    let mut request = request()?;
    request.dependents = vec![Dependent {
        artifact_id: artifact()?,
        kind: ArtifactKind::Evidence,
        state: DependentState::Pending,
    }];
    request.derivatives = vec![Derivative {
        derivative_identity: identity(80),
        state: DerivativeState::RoutingActive,
    }];
    let Decision::RemediationRequired(plan) = decide(&request).map_err(|_error| "must validate")?
    else {
        return Err("pending remediation must block the purge");
    };
    assert_eq!(plan.dependents.len(), 1);
    assert_eq!(plan.derivatives, vec![identity(80)]);

    let mut resolved = request.clone();
    resolved.dependents[0].state = DependentState::Invalidated;
    resolved.derivatives[0].state = DerivativeState::Rebuilt {
        rebuild_identity: identity(81),
    };
    let Decision::PurgePlan(plan) = decide(&resolved).map_err(|_error| "request must validate")?
    else {
        return Err("remediated dependents must admit the purge");
    };
    assert!(plan.dependents.is_empty());
    assert_eq!(
        plan.derivatives,
        vec![neural_stream_memory_ir_core::retention::DerivativePlan {
            derivative_identity: identity(80),
            disposition: DerivativeDisposition::Rebuilt {
                rebuild_identity: identity(81),
            },
        }]
    );
    Ok(())
}

#[test]
fn incomplete_or_inconsistent_inventory_fails_closed() -> TestResult {
    let mut missing_source = request()?;
    missing_source.required_copies = vec![identity(4)];
    let mut unobserved = request()?;
    unobserved.locations[0].observed = false;
    assert_eq!(decide(&missing_source), Err(Error::InvalidInventory));
    let Decision::PurgePlan(plan) = decide(&unobserved).map_err(|_error| "must validate")? else {
        return Err("an unobserved location still plans a purge");
    };
    assert!(!plan.is_inventory_complete);

    let mut caller_incomplete = request()?;
    caller_incomplete.inventory_complete = false;
    let Decision::PurgePlan(plan) =
        decide(&caller_incomplete).map_err(|_error| "request must validate")?
    else {
        return Err("incomplete enumeration must still produce a plan");
    };
    assert!(!plan.is_inventory_complete);

    let mut unobserved_secondary = request()?;
    unobserved_secondary
        .locations
        .iter_mut()
        .find(|location| location.class == LocationClass::Cache)
        .expect("cache location")
        .observed = false;
    let Decision::PurgePlan(plan) =
        decide(&unobserved_secondary).map_err(|_error| "request must validate")?
    else {
        return Err("unobserved secondary location must still produce a plan");
    };
    assert!(!plan.is_inventory_complete);
    Ok(())
}

#[test]
fn unbound_authority_decision_never_authorizes_a_destructive_effect() -> TestResult {
    let mut purge = request()?;
    purge.authority = Some(AuthorityFacts {
        decision_identity: identity(0),
        ..authority()
    });
    assert_eq!(
        decide(&purge).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::AuthorityDenied)
    );

    let mut release = request()?;
    release.holds.push(hold(60));
    release.release = Some(HoldRelease {
        hold_identity: identity(60),
        authority: AuthorityFacts {
            decision_identity: identity(0),
            ..authority()
        },
    });
    assert_eq!(
        decide(&release).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::AuthorityDenied)
    );
    Ok(())
}

#[test]
fn unbound_reviewed_policy_identity_is_not_a_policy() -> TestResult {
    let mut request = request()?;
    request.policy.policy_identity = identity(0);
    assert_eq!(decide(&request), Err(Error::InvalidPolicy));
    Ok(())
}

// Every declared retention bound is inclusive and rejects one more.
#[test]
fn declared_retention_bounds_are_inclusive_and_exclusive_by_one() -> TestResult {
    let locations = |count: u16| -> Vec<LocationInventory> {
        (0..count)
            .map(|index| {
                location(
                    LocationClass::Primary,
                    u8::try_from(10 + index).unwrap(),
                    true,
                )
            })
            .collect()
    };
    let dependents = |count: u16| -> Vec<Dependent> {
        (0..count)
            .map(|index| Dependent {
                artifact_id: ArtifactId::parse(format!("dependent-{index}")).unwrap(),
                kind: ArtifactKind::Evidence,
                state: DependentState::Invalidated,
            })
            .collect()
    };
    let derivatives = |count: u16| -> Vec<Derivative> {
        (0..count)
            .map(|index| Derivative {
                derivative_identity: identity(u8::try_from(80 + index).unwrap()),
                state: DerivativeState::RoutingDisabled,
            })
            .collect()
    };
    let holds = |count: u16| -> Vec<Hold> {
        (0..count)
            .map(|index| hold(u8::try_from(60 + index).unwrap()))
            .collect()
    };
    let request = |locations, dependents, derivatives, holds| -> Result<Request, &'static str> {
        let mut request = request()?;
        request.locations = locations;
        request.dependents = dependents;
        request.derivatives = derivatives;
        request.holds = holds;
        Ok(request)
    };

    assert_eq!(policy().max_locations, 4);
    assert_eq!(policy().max_holds, 4);

    let at_maximum = request(locations(4), dependents(4), derivatives(4), holds(4))?;
    assert_eq!(
        decide(&at_maximum).map_err(|_error| "request must validate")?,
        Decision::Retain
    );

    let over_locations = request(locations(5), dependents(4), derivatives(4), holds(4))?;
    assert_eq!(
        decide(&over_locations),
        Err(Error::LimitExceeded("locations"))
    );
    let over_dependents = request(locations(4), dependents(5), derivatives(4), holds(4))?;
    assert_eq!(
        decide(&over_dependents),
        Err(Error::LimitExceeded("dependents"))
    );
    let over_derivatives = request(locations(4), dependents(4), derivatives(5), holds(4))?;
    assert_eq!(
        decide(&over_derivatives),
        Err(Error::LimitExceeded("derivatives"))
    );
    let over_holds = request(locations(4), dependents(4), derivatives(4), holds(5))?;
    assert_eq!(decide(&over_holds), Err(Error::LimitExceeded("holds")));
    Ok(())
}

#[test]
fn complete_inventory_claims_need_every_required_copy_and_a_primary() -> TestResult {
    // A required copy the enumeration never located keeps the claim open even
    // when every location it did list was observed.
    let mut unlocated = request()?;
    unlocated.required_copies = vec![identity(3), identity(12)];
    let Decision::PurgePlan(plan) = decide(&unlocated).map_err(|_error| "must validate")? else {
        return Err("an expired payload must plan a purge");
    };
    assert_eq!(plan.locations.len(), 2);
    assert!(!plan.is_inventory_complete);

    // Observed cache copies are not a whole-payload inventory: the source needs
    // an observed primary location too.
    let mut no_primary = request()?;
    no_primary
        .locations
        .retain(|location| location.class == LocationClass::Cache);
    let Decision::PurgePlan(plan) = decide(&no_primary).map_err(|_error| "must validate")? else {
        return Err("an expired payload must plan a purge");
    };
    assert!(!plan.is_inventory_complete);
    Ok(())
}

#[test]
fn an_active_hold_retains_a_detected_secret_until_it_is_released() -> TestResult {
    let mut held = request()?;
    held.sensitivity = SensitivityClass::SecretDetected {
        detector: identity(70),
    };
    held.holds.push(hold(60));
    assert_eq!(
        decide(&held).map_err(|_error| "request must validate")?,
        Decision::Retain
    );

    let mut released = held;
    released.release = Some(HoldRelease {
        hold_identity: identity(60),
        authority: authority(),
    });
    let Decision::Redact(plan) = decide(&released).map_err(|_error| "request must validate")?
    else {
        return Err("a released hold no longer blocks redaction");
    };
    assert_eq!(plan.source_content_identity, identity(3));
    Ok(())
}

// Inventory validation requires a non-empty copy set that names the source, a
// reviewed policy with every bound positive, and a forward authority window.
#[test]
fn inventory_policy_and_window_shape_are_refused() -> TestResult {
    // An empty copy set is refused through the source-copy clause (an empty list
    // never names the source), so emptiness is pinned as behaviour, not isolated.
    let mut empty_copies = request()?;
    empty_copies.required_copies.clear();
    assert_eq!(decide(&empty_copies), Err(Error::InvalidInventory));

    // Only the source-copy clause can reject this: no location references a
    // retained identifier.
    let mut unnamed_source = request()?;
    unnamed_source.required_copies = vec![identity(4)];
    unnamed_source.locations.clear();
    unnamed_source.inventory_complete = false;
    assert_eq!(decide(&unnamed_source), Err(Error::InvalidInventory));

    // The required-copy set is bounded by the location bound, and every required
    // copy and listed location is present, distinct and part of that set.
    let mut widest_copies = request()?;
    widest_copies.required_copies = vec![identity(3), identity(12), identity(13), identity(14)];
    assert!(matches!(
        decide(&widest_copies).map_err(|_error| "four required copies must validate")?,
        Decision::PurgePlan(_)
    ));
    let mut crowded_copies = widest_copies.clone();
    crowded_copies.required_copies.push(identity(15));
    assert_eq!(decide(&crowded_copies), Err(Error::InvalidInventory));
    for copies in [
        vec![identity(3), identity(0)],
        vec![identity(3), identity(3)],
    ] {
        let mut request = request()?;
        request.required_copies = copies;
        assert_eq!(decide(&request), Err(Error::InvalidInventory));
    }
    for adjust in [
        (|location: &mut LocationInventory| location.location_identity = identity(0))
            as fn(&mut LocationInventory),
        |location: &mut LocationInventory| location.content_identity = identity(0),
        |location: &mut LocationInventory| location.content_identity = identity(4),
    ] {
        let mut request = request()?;
        adjust(&mut request.locations[1]);
        assert_eq!(decide(&request), Err(Error::InvalidInventory));
    }

    for adjust in [
        (|policy: &mut neural_stream_memory_ir_core::retention::Policy| {
            policy.max_locations = 0;
        }) as fn(&mut neural_stream_memory_ir_core::retention::Policy),
        |policy: &mut neural_stream_memory_ir_core::retention::Policy| {
            policy.max_dependents = 0;
        },
        |policy: &mut neural_stream_memory_ir_core::retention::Policy| {
            policy.max_derivatives = 0;
        },
        |policy: &mut neural_stream_memory_ir_core::retention::Policy| {
            policy.max_holds = 0;
        },
    ] {
        let mut request = request()?;
        adjust(&mut request.policy);
        assert_eq!(decide(&request), Err(Error::InvalidPolicy));
    }

    let mut backward = request()?;
    let mut facts = authority();
    facts.valid_until = facts.observed_at - 1;
    backward.authority = Some(facts);
    assert_eq!(decide(&backward), Err(Error::InvalidAuthorityWindow));

    Ok(())
}

// Hold-release authority expires at its bound, exclusive, and the denial fires at
// exactly that instant.
#[test]
fn hold_release_expires_at_its_exclusive_bound() -> TestResult {
    let mut request = request()?;
    request.holds = vec![hold(60)];
    let mut release_facts = authority();
    release_facts.valid_until = 250;
    request.release = Some(neural_stream_memory_ir_core::retention::HoldRelease {
        hold_identity: identity(60),
        authority: release_facts,
    });
    assert_eq!(
        decide(&request).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::AuthorityExpired)
    );
    Ok(())
}

// A purge needs authority observed no later than the decision instant; each kind
// of unresolved dependent or derivative blocks it on its own unless the policy
// admits unresolved remediation; and redaction only happens when the policy
// requires it.
#[test]
fn authority_onset_remediation_and_redaction_policy_are_exact() -> TestResult {
    let observed_at = |instant: i64| -> Result<Request, &'static str> {
        let mut request = request()?;
        request.authority = Some(AuthorityFacts {
            observed_at: instant,
            ..authority()
        });
        Ok(request)
    };
    assert!(matches!(
        decide(&observed_at(250)?).map_err(|_error| "request must validate")?,
        Decision::PurgePlan(_)
    ));
    assert_eq!(
        decide(&observed_at(251)?).map_err(|_error| "request must validate")?,
        Decision::Deny(Denial::AuthorityDenied)
    );

    let blocked = |dependents: Vec<DependentState>,
                   derivatives: Vec<DerivativeState>,
                   allows_unresolved: bool|
     -> Result<Decision, &'static str> {
        let mut request = request()?;
        request.policy.allows_unresolved_remediation = allows_unresolved;
        request.dependents = dependents
            .into_iter()
            .map(|state| Dependent {
                artifact_id: artifact().unwrap(),
                kind: ArtifactKind::Evidence,
                state,
            })
            .collect();
        request.derivatives = derivatives
            .into_iter()
            .map(|state| Derivative {
                derivative_identity: identity(80),
                state,
            })
            .collect();
        decide(&request).map_err(|_error| "request must validate")
    };
    let approved = DependentState::ApprovedUnresolved {
        approval: identity(81),
    };
    for (dependents, derivatives) in [
        (vec![DependentState::Pending], Vec::new()),
        (vec![approved], Vec::new()),
        (Vec::new(), vec![DerivativeState::RoutingActive]),
        (Vec::new(), vec![DerivativeState::RoutingDisabled]),
    ] {
        let Decision::RemediationRequired(plan) =
            blocked(dependents.clone(), derivatives.clone(), false)?
        else {
            return Err("one unresolved item must block the purge");
        };
        assert_eq!(plan.dependents.len(), dependents.len());
        assert_eq!(plan.derivatives.len(), derivatives.len());
    }
    assert!(matches!(
        blocked(vec![approved], vec![DerivativeState::RoutingDisabled], true)?,
        Decision::PurgePlan(_)
    ));

    let mut unredacted = request()?;
    unredacted.policy.requires_redaction = false;
    unredacted.sensitivity = SensitivityClass::SecretDetected {
        detector: identity(70),
    };
    assert!(matches!(
        decide(&unredacted).map_err(|_error| "request must validate")?,
        Decision::PurgePlan(_)
    ));
    Ok(())
}

// Hold identities are unique in a retention request.
#[test]
fn duplicate_hold_identity_is_rejected() -> TestResult {
    let mut request = request()?;
    request.holds = vec![hold(60), hold(60)];
    assert_eq!(decide(&request), Err(Error::DuplicateEntry("holds")));
    Ok(())
}

// Location identities are unique in an enumerated inventory.
#[test]
fn duplicate_location_identity_is_rejected() -> TestResult {
    let mut request = request()?;
    request.locations[1].location_identity = request.locations[0].location_identity;
    assert_eq!(decide(&request), Err(Error::DuplicateEntry("locations")));
    Ok(())
}

// Derivative identities are unique in a retention request.
#[test]
fn duplicate_derivative_identity_is_rejected() -> TestResult {
    let mut request = request()?;
    request.derivatives = vec![
        Derivative {
            derivative_identity: identity(80),
            state: DerivativeState::RoutingActive,
        },
        Derivative {
            derivative_identity: identity(80),
            state: DerivativeState::RoutingActive,
        },
    ];
    assert_eq!(decide(&request), Err(Error::DuplicateEntry("derivatives")));
    Ok(())
}

// Dependent artifacts are unique in a retention request. A dependent listed
// as both invalidated and approved-unresolved would otherwise reach a purge.
#[test]
fn duplicate_dependent_artifact_is_rejected() -> TestResult {
    let mut request = request()?;
    request.policy.allows_unresolved_remediation = true;
    let dependent = |state| -> Result<Dependent, &'static str> {
        Ok(Dependent {
            artifact_id: ArtifactId::parse("dependent-1")
                .map_err(|_error| "dependent identity must validate")?,
            kind: ArtifactKind::Evidence,
            state,
        })
    };
    request.dependents = vec![
        dependent(DependentState::Invalidated)?,
        dependent(DependentState::ApprovedUnresolved {
            approval: identity(81),
        })?,
    ];
    assert_eq!(decide(&request), Err(Error::DuplicateEntry("dependents")));
    Ok(())
}

// A purge may run past an unresolved dependent only on a recorded policy
// approval, so the plan carries each such dependent with its approval into
// the receipt, in artifact order. An invalidated dependent is resolved and is
// not carried, and a cache eviction consults no dependent and carries none.
#[test]
fn an_approved_unresolved_dependent_is_carried_with_its_approval() -> TestResult {
    use neural_stream_memory_ir_core::retention::ApprovedDependent;

    let dependent = |name: &str, state| -> Result<Dependent, &'static str> {
        Ok(Dependent {
            artifact_id: ArtifactId::parse(name).map_err(|_error| "dependent identity")?,
            kind: ArtifactKind::Evidence,
            state,
        })
    };
    let mut request = request()?;
    request.policy.allows_unresolved_remediation = true;
    request.dependents = vec![
        dependent(
            "dependent-c",
            DependentState::ApprovedUnresolved {
                approval: identity(82),
            },
        )?,
        dependent("dependent-a", DependentState::Invalidated)?,
        dependent(
            "dependent-b",
            DependentState::ApprovedUnresolved {
                approval: identity(81),
            },
        )?,
    ];
    let Decision::PurgePlan(plan) = decide(&request).map_err(|_error| "request must validate")?
    else {
        return Err("approved and invalidated dependents must admit the purge");
    };
    assert!(plan.dependents.is_empty());
    assert_eq!(
        plan.approved_dependents,
        [
            ApprovedDependent {
                artifact_id: ArtifactId::parse("dependent-b").map_err(|_error| "identity")?,
                approval: identity(81),
            },
            ApprovedDependent {
                artifact_id: ArtifactId::parse("dependent-c").map_err(|_error| "identity")?,
                approval: identity(82),
            },
        ]
    );

    let mut eviction = request.clone();
    eviction.scope = Scope::CacheOnly;
    let Decision::PurgePlan(plan) = decide(&eviction).map_err(|_error| "request must validate")?
    else {
        return Err("cache scope must plan eviction");
    };
    assert_eq!(plan.state, DeletionState::Evicted);
    assert!(plan.approved_dependents.is_empty());
    Ok(())
}

// The all-zero digest names nothing. A hold, a release, a derivative, a
// rebuild, a dependent's approval, a secret detector, or a lineage root named
// by it is refused before any plan: an absent approval or rebuild would
// otherwise let a purge run past the dependent or derivative that blocks it,
// and an absent detector would redact a payload nothing was detected in. Each
// case first shows the plan the same request reaches with a bound identity.
#[test]
fn an_absent_identity_is_refused_before_any_plan() -> TestResult {
    struct Case {
        label: &'static str,
        /// Name one identity with the given value; everything else is bound.
        set: fn(&mut Request, ContentIdentity),
        /// The decision the request reaches when that identity is bound.
        when_bound: fn(&Decision) -> bool,
    }
    let cases = [
        Case {
            label: "hold",
            set: |request, value| {
                request.holds = vec![Hold {
                    hold_identity: value,
                    basis: "reviewed-hold".to_owned(),
                }];
            },
            when_bound: |decision| matches!(decision, Decision::Retain),
        },
        Case {
            label: "release",
            set: |request, value| {
                request.holds = vec![hold(90)];
                request.release = Some(HoldRelease {
                    hold_identity: value,
                    authority: authority(),
                });
            },
            when_bound: |decision| matches!(decision, Decision::PurgePlan(plan) if plan.released_holds == [identity(90)]),
        },
        Case {
            label: "derivative",
            set: |request, value| {
                request.derivatives = vec![Derivative {
                    derivative_identity: value,
                    state: DerivativeState::RoutingDisabled,
                }];
            },
            when_bound: |decision| matches!(decision, Decision::RemediationRequired(_)),
        },
        Case {
            label: "rebuild",
            set: |request, value| {
                request.derivatives = vec![Derivative {
                    derivative_identity: identity(80),
                    state: DerivativeState::Rebuilt {
                        rebuild_identity: value,
                    },
                }];
            },
            when_bound: |decision| matches!(decision, Decision::PurgePlan(_)),
        },
        Case {
            label: "approval",
            set: |request, value| {
                request.policy.allows_unresolved_remediation = true;
                request.dependents = vec![Dependent {
                    artifact_id: ArtifactId::parse("dependent-1").expect("dependent identity"),
                    kind: ArtifactKind::Evidence,
                    state: DependentState::ApprovedUnresolved { approval: value },
                }];
            },
            when_bound: |decision| matches!(decision, Decision::PurgePlan(_)),
        },
        Case {
            label: "lineage",
            set: |request, value| request.lineage_identity = Some(value),
            when_bound: |decision| matches!(decision, Decision::PurgePlan(_)),
        },
        Case {
            label: "detector",
            set: |request, value| {
                request.sensitivity = SensitivityClass::SecretDetected { detector: value };
            },
            when_bound: |decision| matches!(decision, Decision::Redact(_)),
        },
    ];
    for case in cases {
        let mut bound = request()?;
        (case.set)(&mut bound, identity(90));
        let decision = decide(&bound).map_err(|_error| "a bound identity must validate")?;
        assert!((case.when_bound)(&decision), "{}: {decision:?}", case.label);
        let mut absent = request()?;
        (case.set)(&mut absent, identity(0));
        assert_eq!(
            decide(&absent),
            Err(Error::MissingIdentity),
            "{}",
            case.label
        );
    }

    // Absence is reported before repetition: two holds that both name the
    // absent identity are refused as absent.
    let mut twice = request()?;
    twice.holds = vec![hold(0), hold(0)];
    assert_eq!(decide(&twice), Err(Error::MissingIdentity));
    Ok(())
}
