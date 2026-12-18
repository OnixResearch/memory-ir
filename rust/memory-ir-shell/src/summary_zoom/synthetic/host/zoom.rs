//! Observed restricted fixed-zoom audit before a principal sees any span.

use std::fmt::Write;

pub(super) fn is_reviewed_audit(
    config: &super::Config,
    audit: &crate::summary_zoom::zoom::Audit<'_>,
) -> bool {
    audit.principal == config.principal_identity
        && audit.policy == config.query_policy_identity
        && audit.node_epoch.content_identity().digest_bytes() != [0; 32]
        && audit.source_epoch.content_identity().digest_bytes() != [0; 32]
        && audit.admitted == audit.candidate.is_some()
}

pub(super) fn serialize_audit(
    audit: &crate::summary_zoom::zoom::Audit<'_>,
) -> Result<String, std::fmt::Error> {
    let mut exact = format!(
        "synthetic-restricted-fixed-zoom-v1\nartifact={}\nprincipal={:?}\nnode_epoch={:?}\nsource_epoch={:?}\npolicy={:?}\nadmitted={}\nbounds={:?}\n",
        audit.artifact.as_str(),
        audit.principal,
        audit.node_epoch,
        audit.source_epoch,
        audit.policy,
        audit.admitted,
        audit.bounds,
    );
    append_audit_evidence(&mut exact, audit)?;
    Ok(exact)
}

pub(super) fn append_audit_evidence(
    exact: &mut impl Write,
    audit: &crate::summary_zoom::zoom::Audit<'_>,
) -> Result<(), std::fmt::Error> {
    if let Some(candidate) = audit.candidate {
        write!(
            exact,
            "manifest={:?}\ncontent={:?}\n",
            candidate.manifest, candidate.content
        )?;
    }
    for leaf in audit.leaves {
        writeln!(
            exact,
            "source={:?} child={:?} span={}..{} valid={}",
            leaf.source, leaf.child, leaf.start_bytes, leaf.end_bytes, leaf.chronology,
        )?;
    }
    Ok(())
}

impl crate::summary_zoom::zoom::AuditPort for super::Repository {
    fn record_zoom(
        &mut self,
        audit: &crate::summary_zoom::zoom::Audit<'_>,
    ) -> Result<(), crate::summary_zoom::lineage::Error> {
        let unavailable = || crate::summary_zoom::lineage::Error::Unavailable;
        if !is_reviewed_audit(&self.config, audit) {
            return Err(unavailable());
        }
        let next = self.audit_count.checked_add(1).ok_or_else(unavailable)?;
        let exact = serialize_audit(audit).map_err(|_| unavailable())?;
        let name = format!("audit-{next}");
        self.store
            .immutable(&name, exact.as_bytes())
            .map_err(|_| unavailable())?;
        if !self.store.matches(&name, exact.as_bytes()).unwrap_or(false) {
            return Err(unavailable());
        }
        self.audit_count = next;
        Ok(())
    }
}
