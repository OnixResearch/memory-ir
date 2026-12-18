//! Typed skill admission and invocation, then parametric adapter routing.

type Run = super::super::Run;
type Step = super::super::Step;
type Host = super::super::super::simulator::Host;
type Error = super::super::super::Error;
type Routed = (
    neural_stream_memory_ir_core::materialization::AdapterManifest,
    neural_stream_memory_ir_core::materialization::routing::Scope,
);
/// Admitted evidence content and artifact names, in admission order.
type Evidence = [(
    neural_stream_memory_ir_contracts_core::ContentIdentity,
    String,
)];

/// Admit the typed skill, invoke it, and route the parametric adapter.
pub(in super::super) fn skill(run: &mut Run, host: &mut Host) -> Result<Step, Error> {
    debug_assert!(!run.context.is_skill_admitted);
    debug_assert!(run.context.manifest.is_none());
    let Some(claim) = run
        .context
        .resolution
        .as_ref()
        .and_then(|resolution| resolution.effect.selected_claim)
    else {
        return Ok(Step::Denied("skill:missing-resolved-claim".to_string()));
    };
    let admission = match super::super::super::simulator::tool::admit(
        run.control == super::super::Control::PoisonedSkill,
    ) {
        Ok(admission) => admission,
        Err(error) => return Ok(Step::Denied(format!("skill:{}", error.code()))),
    };
    if let Some(denial) = super::super::admit(run, host, "tool-inspect-belief") {
        return Ok(Step::Denied(denial));
    }
    host.invoke(&admission);
    run.context.is_skill_admitted = true;
    let is_expired = run.control == super::super::Control::UnauthorizedInference;
    let (manifest, scope) = install_routing(host, &run.context.evidence, is_expired)?;
    if let Some(denial) = super::super::admit(run, host, "adapter-inference") {
        return Ok(Step::Denied(denial));
    }
    let attempt = crate::materialization::routing::execute(host, &manifest, scope);
    let (
        Some(neural_stream_memory_ir_core::materialization::routing::Decision::Adapter(_)),
        Some(accepted),
    ) = (attempt.decision, attempt.accepted)
    else {
        return Ok(Step::Denied(format!("adapter:{:?}", attempt.failure)));
    };
    debug_assert_ne!(claim, accepted);
    derive_from_claim(run)?;
    run.context.manifest = Some(manifest);
    Ok(routed(&admission, accepted))
}

/// Record that the adapter and skill artifacts derive from the resolved claim.
fn derive_from_claim(run: &mut Run) -> Result<(), Error> {
    for name in [super::super::ADAPTER_ARTIFACT, super::super::SKILL_ARTIFACT] {
        run.context
            .edges
            .push(neural_stream_memory_ir_planner_core::DependencyEdge {
                source: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                    super::super::CLAIM_ARTIFACT,
                )
                .map_err(|_error| Error::Fixture("claim artifact"))?,
                target: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
                    .map_err(|_error| Error::Fixture("derived artifact"))?,
                relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
                provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
            });
    }
    Ok(())
}

/// Offer the invoked skill operations and the accepted adapter candidate.
fn routed(
    admission: &neural_stream_concatenative_skill_core::SkillAdmission,
    accepted: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Step {
    let operations = admission
        .operations()
        .iter()
        .map(|identity| {
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*identity.bytes())
        })
        .collect::<Vec<_>>();
    debug_assert!(!operations.is_empty());
    debug_assert!(!super::super::super::is_zero(accepted));
    let output = super::super::super::bind(
        "neural-stream.pilot-skill.v1",
        &[operations.as_slice(), &[accepted]].concat(),
    );
    super::super::observed(
        [
            super::super::super::bind("neural-stream.pilot-skill-input.v1", &operations),
            output,
            super::super::super::wiring::adapter_identity(
                super::super::super::wiring::ADAPTERS[5].1,
            ),
            super::super::super::id(0x33),
        ],
        format!(
            "operations={} adapter-candidate={}",
            operations.len(),
            super::super::super::hex(accepted)
        ),
    )
}

/// The pilot adapter's manifest: the frozen study recipe, trained on every
/// admitted evidence item the committed claim derives from, so a retraction
/// of any of them taints it. Its identity and evidence set bind those items.
fn adapter_manifest(
    evidence: &Evidence,
) -> Result<neural_stream_memory_ir_core::materialization::AdapterManifest, Error> {
    let mut draft = crate::materialization::fixture::study::manifest()
        .map_err(|_error| Error::Fixture("adapter manifest"))?
        .bindings()
        .clone();
    let mut sources = Vec::with_capacity(evidence.len());
    for (content, name) in evidence {
        sources.push(
            neural_stream_memory_ir_core::materialization::SourceDependency {
                artifact: super::super::artifact_id(name)?,
                content: *content,
                role: neural_stream_memory_ir_core::materialization::SourceRole::Internalized,
            },
        );
    }
    sources.sort_by(|left, right| left.artifact.cmp(&right.artifact));
    let contents = sources
        .iter()
        .map(|source| source.content)
        .collect::<Vec<_>>();
    let corpus = super::super::super::bind("neural-stream.pilot-adapter-corpus.v1", &contents);
    draft.identity = super::super::super::bind(
        "neural-stream.pilot-adapter-manifest.v1",
        &[draft.identity, corpus],
    );
    draft.evidence_set = neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(corpus);
    draft.sources = sources;
    neural_stream_memory_ir_core::materialization::admit_manifest(draft)
        .map_err(|_error| Error::Fixture("adapter manifest"))
}

/// Install current routing facts for the pilot's promoted adapter on the host.
fn install_routing(
    host: &mut Host,
    evidence: &Evidence,
    is_expired: bool,
) -> Result<Routed, Error> {
    let manifest = adapter_manifest(evidence)?;
    let case = crate::materialization::fixture::study::routing_case(
        manifest.clone(),
        crate::materialization::fixture::study::Lifecycle {
            status: neural_stream_memory_ir_core::materialization::AdapterStatus::Promoted,
            is_fenced: false,
            is_exact_memory: false,
        },
    );
    let mut authority = case.authority;
    if is_expired {
        authority.current_time = authority.valid_until;
    }
    let scope = case.request.scope;
    host.routing = Some(crate::materialization::routing::Facts {
        request: case.request,
        evidence: case.evidence,
        authority,
        fallback: case.fallback,
    });
    debug_assert!(host.routing.is_some());
    debug_assert!(authority.current_time <= authority.valid_until);
    Ok((manifest, scope))
}

#[cfg(test)]
mod tests {
    #[test]
    fn missing_selected_claim_denies_before_skill_or_adapter_effects() -> Result<(), super::Error> {
        let mut root =
            super::super::super::super::compose(&super::super::super::super::declaration())?;
        let mut run = super::super::super::super::run_until(
            &mut root,
            super::super::super::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Runtime,
        )?;
        let resolution = run
            .context
            .resolution
            .as_mut()
            .ok_or(super::Error::Fixture("resolved claim"))?;
        assert!(resolution.effect.selected_claim.take().is_some());
        let effects_before = root.host.effects;
        let edges_before = run.context.edges.len();
        assert!(!run.step(
            &mut root.host,
            neural_stream_memory_ir_core::pilot::Stage::Skill
        )?);
        assert_eq!(
            run.denial.as_ref().map(|(_stage, reason)| reason.as_str()),
            Some("skill:missing-resolved-claim")
        );
        assert_eq!(root.host.effects, effects_before);
        assert_eq!(run.context.edges.len(), edges_before);
        assert!(!run.context.is_skill_admitted);
        assert!(run.context.manifest.is_none());
        Ok(())
    }

    #[test]
    // Successful skill routing retains both the admission state and derived dependency edges.
    fn successful_skill_routing_records_admission() -> Result<(), super::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let run = crate::pilot::run_until(
            &mut root,
            super::super::super::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Skill,
        )?;
        assert!(run.context.is_skill_admitted);
        assert_eq!(run.context.edges.len(), 5);
        assert!(run.context.manifest.is_some());
        Ok(())
    }

    #[test]
    // The routed adapter is trained on the admitted evidence, under its own identity.
    fn adapter_manifest_binds_the_admitted_evidence() -> Result<(), super::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let run = crate::pilot::run_until(
            &mut root,
            super::super::super::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Skill,
        )?;
        let manifest = run
            .context
            .manifest
            .as_ref()
            .ok_or(super::Error::Fixture("adapter manifest"))?;
        let sources = manifest
            .bindings()
            .sources
            .iter()
            .map(|source| (source.artifact.as_str(), source.content))
            .collect::<Vec<_>>();
        let mut admitted = run
            .context
            .evidence
            .iter()
            .map(|(content, name)| (name.as_str(), *content))
            .collect::<Vec<_>>();
        admitted.sort();
        assert_eq!(sources, admitted);
        let study = crate::materialization::fixture::study::manifest()
            .map_err(|_error| super::Error::Fixture("study manifest"))?;
        assert_ne!(manifest.bindings().identity, study.bindings().identity);
        assert_ne!(
            manifest.bindings().evidence_set,
            study.bindings().evidence_set
        );
        Ok(())
    }
}
