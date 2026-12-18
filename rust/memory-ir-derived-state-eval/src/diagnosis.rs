//! Failure localization after MemDerive's Algorithm 1.
//!
//! Every node of the gold derivation DAG is probed twice. The inherited probe
//! answers a child in the context the system under test gathered for its
//! parent's question; the targeted probe answers a node in the context gathered
//! for its own question. The walk starts at a wrong root and descends through
//! children that are wrong in their parent's context. A node whose children
//! are all right there lies on the failure frontier, and its targeted probe
//! classifies it.

/// Class of one frontier node.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum FailureClass {
    /// The system under test returns the state when asked for it directly,
    /// but the question that needs it does not gather it.
    Ungathered,
    /// A record the system under test cannot return even when asked for it
    /// directly.
    Unretrievable,
    /// A derived state the system under test gets wrong even when asked for it
    /// directly, although its inputs are gathered. The query root counts as a
    /// derived state.
    Misderived,
}

/// One node of a gold derivation DAG.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Node {
    /// The query itself: the root of the DAG.
    Query,
    /// An artifact below the root.
    Artifact(&'static str),
}

/// One frontier node and its class.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Frontier {
    /// Where the system under test first departs from the gold derivation.
    pub node: Node,
    /// Why it departs there.
    pub class: FailureClass,
}

/// One DAG node by index.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Probe {
    Root,
    Artifact(usize),
}

/// Everything the walk needs, already computed by the caller for one wrong
/// answer.
pub(crate) struct Probes<'a> {
    pub(crate) artifacts: &'a [crate::fixture::Artifact],
    /// Gold state of every artifact at this checkpoint.
    pub(crate) gold: &'a [Option<crate::rules::Derived>],
    /// Children of the root.
    pub(crate) holders: &'a [usize],
    /// Children of every artifact node.
    pub(crate) dag: &'a alloc::collections::BTreeMap<usize, alloc::vec::Vec<usize>>,
    /// Reader states in the context gathered for the query.
    pub(crate) root_context: &'a [Option<&'static str>],
    /// Reader states in the context gathered for each artifact node's own
    /// question.
    pub(crate) node_contexts:
        &'a alloc::collections::BTreeMap<usize, alloc::vec::Vec<Option<&'static str>>>,
}

impl Probes<'_> {
    fn is_correct(&self, context: &[Option<&'static str>], index: usize) -> bool {
        self.gold[index]
            .as_ref()
            .is_some_and(|derived| context[index] == Some(derived.value))
    }

    fn context(&self, node: Probe) -> Option<&[Option<&'static str>]> {
        match node {
            Probe::Root => Some(self.root_context),
            Probe::Artifact(index) => self
                .node_contexts
                .get(&index)
                .map(alloc::vec::Vec::as_slice),
        }
    }

    fn children(&self, node: Probe) -> &[usize] {
        match node {
            Probe::Root => self.holders,
            Probe::Artifact(index) => self.dag.get(&index).map_or(&[], alloc::vec::Vec::as_slice),
        }
    }

    fn is_targeted_correct(&self, node: Probe) -> bool {
        match node {
            // The query's own context is the root's targeted context, and the
            // caller walks only wrong answers.
            Probe::Root => false,
            Probe::Artifact(index) => self
                .context(node)
                .is_some_and(|context| self.is_correct(context, index)),
        }
    }

    fn is_derived(&self, node: Probe) -> bool {
        match node {
            Probe::Root => true,
            Probe::Artifact(index) => {
                !matches!(self.artifacts[index].kind, crate::fixture::Kind::Record(_))
            }
        }
    }
}

/// Locate and classify the failure frontier of one wrong answer.
pub(crate) fn localize(probes: &Probes<'_>) -> alloc::collections::BTreeSet<(Probe, FailureClass)> {
    let mut frontier = alloc::collections::BTreeSet::new();
    let mut visited = alloc::collections::BTreeSet::new();
    let mut pending = alloc::vec![Probe::Root];
    while let Some(node) = pending.pop() {
        if !visited.insert(node) {
            continue;
        }
        let wrong: alloc::vec::Vec<usize> =
            probes
                .context(node)
                .map_or_else(alloc::vec::Vec::new, |context| {
                    probes
                        .children(node)
                        .iter()
                        .copied()
                        .filter(|child| !probes.is_correct(context, *child))
                        .collect()
                });
        if !wrong.is_empty() {
            pending.extend(wrong.into_iter().rev().map(Probe::Artifact));
        } else if probes.is_targeted_correct(node) {
            frontier.insert((node, FailureClass::Ungathered));
        } else if probes.is_derived(node) {
            frontier.insert((node, FailureClass::Misderived));
        } else {
            frontier.insert((node, FailureClass::Unretrievable));
        }
    }
    frontier
}
