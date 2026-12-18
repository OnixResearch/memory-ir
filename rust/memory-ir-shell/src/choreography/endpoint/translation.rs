const MAX_QUOTATION_WORDS: usize = 256;
const MAX_MAPPING_FRAMES: usize = 1_024;
const MAX_BRANCH_COUNT: u32 = 256;

struct ActionDraft {
    word: &'static str,
    direction: super::LocalDirection,
    peer: u32,
    label: u32,
    payload: u32,
    owned_value: Option<u32>,
}

struct BranchDraft<'a> {
    word: &'static str,
    peer: Option<u32>,
    branches: &'a [choregraph_choreography::LocalProtocolBranch],
    end: &'static str,
}

struct Frame<'a> {
    node: Option<&'a choregraph_choreography::LocalProtocol>,
    token: Option<&'static str>,
    indexed: Option<(&'static str, u32)>,
}

impl<'a> Frame<'a> {
    const fn node(value: &'a choregraph_choreography::LocalProtocol) -> Self {
        Self {
            node: Some(value),
            token: None,
            indexed: None,
        }
    }

    const fn token(value: &'static str) -> Self {
        Self {
            node: None,
            token: Some(value),
            indexed: None,
        }
    }

    const fn indexed(prefix: &'static str, value: u32) -> Self {
        Self {
            node: None,
            token: None,
            indexed: Some((prefix, value)),
        }
    }

    /// Apply one bounded traversal frame.
    pub fn apply(
        self,
        state: &mut MappingState<'a>,
    ) -> Result<(), crate::choreography::ChoreographyFailure> {
        if let Some(node) = self.node {
            return state.apply_node(node);
        }
        if let Some(token) = self.token {
            return state.push_word(token);
        }
        if let Some((prefix, value)) = self.indexed {
            return state.push_indexed(prefix, value);
        }
        Err(crate::choreography::ChoreographyFailure::TypedQuotation)
    }
}

struct MappingState<'a> {
    words: Vec<neural_stream_concatenative_skill_core::Symbol>,
    steps: Vec<super::TypedMessageStep>,
    frames: Vec<Frame<'a>>,
    branch_count: u32,
    terminal_count: u32,
}

impl<'a> MappingState<'a> {
    fn new(protocol: &'a choregraph_choreography::LocalProtocol) -> Self {
        let mut frames = Vec::with_capacity(MAX_MAPPING_FRAMES);
        frames.push(Frame::node(protocol));
        Self {
            words: Vec::with_capacity(MAX_QUOTATION_WORDS),
            steps: Vec::with_capacity(MAX_QUOTATION_WORDS),
            frames,
            branch_count: 0,
            terminal_count: 0,
        }
    }

    /// Apply one projected Choregraph node.
    pub fn apply_node(
        &mut self,
        node: &'a choregraph_choreography::LocalProtocol,
    ) -> Result<(), crate::choreography::ChoreographyFailure> {
        let result = match node {
            choregraph_choreography::LocalProtocol::End => self.finish_path(),
            choregraph_choreography::LocalProtocol::Send {
                peer,
                label,
                payload_tag,
                next,
            } => self.apply_action(
                ActionDraft {
                    word: "send",
                    direction: super::LocalDirection::Send,
                    peer: peer.0,
                    label: label.0,
                    payload: payload_tag.0,
                    owned_value: None,
                },
                next,
            ),
            choregraph_choreography::LocalProtocol::Receive {
                peer,
                label,
                payload_tag,
                next,
            } => self.apply_action(
                ActionDraft {
                    word: "receive",
                    direction: super::LocalDirection::Receive,
                    peer: peer.0,
                    label: label.0,
                    payload: payload_tag.0,
                    owned_value: None,
                },
                next,
            ),
            choregraph_choreography::LocalProtocol::SendOwned {
                peer,
                label,
                payload_tag,
                value,
                next,
            } => self.apply_action(
                ActionDraft {
                    word: "send-owned",
                    direction: super::LocalDirection::SendOwned,
                    peer: peer.0,
                    label: label.0,
                    payload: payload_tag.0,
                    owned_value: Some(value.0),
                },
                next,
            ),
            choregraph_choreography::LocalProtocol::ReceiveOwned {
                peer,
                label,
                payload_tag,
                value,
                next,
            } => self.apply_action(
                ActionDraft {
                    word: "receive-owned",
                    direction: super::LocalDirection::ReceiveOwned,
                    peer: peer.0,
                    label: label.0,
                    payload: payload_tag.0,
                    owned_value: Some(value.0),
                },
                next,
            ),
            choregraph_choreography::LocalProtocol::InternalChoice { branches } => self
                .apply_branches(BranchDraft {
                    word: "internal-choice",
                    peer: None,
                    branches,
                    end: "choice-end",
                }),
            choregraph_choreography::LocalProtocol::Offer { from, branches } => self
                .apply_branches(BranchDraft {
                    word: "offer",
                    peer: Some(from.0),
                    branches,
                    end: "offer-end",
                }),
        };
        debug_assert!(self.words.len() <= MAX_QUOTATION_WORDS);
        debug_assert!(self.frames.len() <= MAX_MAPPING_FRAMES);
        result
    }

    fn apply_action(
        &mut self,
        draft: ActionDraft,
        next: &'a choregraph_choreography::LocalProtocol,
    ) -> Result<(), crate::choreography::ChoreographyFailure> {
        self.push_word(draft.word)?;
        self.push_indexed("peer", draft.peer)?;
        self.push_indexed("label", draft.label)?;
        self.push_indexed("payload", draft.payload)?;
        if let Some(value) = draft.owned_value {
            self.push_indexed("value", value)?;
        }
        if self.steps.len() >= MAX_QUOTATION_WORDS {
            return Err(crate::choreography::ChoreographyFailure::TypedQuotation);
        }
        self.steps.push(super::TypedMessageStep {
            direction: draft.direction,
            peer: draft.peer,
            label: draft.label,
            payload: neural_stream_concatenative_skill_core::ValueType::new(
                format!("message-payload-{}", draft.payload).as_str(),
            )?,
            owned_value: draft.owned_value,
        });
        self.push_frame(Frame::node(next))
    }

    fn apply_branches(
        &mut self,
        draft: BranchDraft<'a>,
    ) -> Result<(), crate::choreography::ChoreographyFailure> {
        // A choice or offer without a branch has no terminal path, and
        // Choregraph refuses one; so does this mapping.
        if draft.branches.is_empty() {
            return Err(crate::choreography::ChoreographyFailure::TypedQuotation);
        }
        self.push_word(draft.word)?;
        if let Some(value) = draft.peer {
            self.push_indexed("peer", value)?;
        }
        let branch_count = self.branch_count.saturating_add(
            u32::try_from(draft.branches.len())
                .map_err(|_error| crate::choreography::ChoreographyFailure::TypedQuotation)?,
        );
        if branch_count > MAX_BRANCH_COUNT {
            return Err(crate::choreography::ChoreographyFailure::TypedQuotation);
        }
        self.branch_count = branch_count;
        self.push_frame(Frame::token(draft.end))?;
        for branch in draft.branches.iter().rev() {
            self.push_frame(Frame::token("branch-end"))?;
            self.push_frame(Frame::node(&branch.body))?;
            self.push_frame(Frame::indexed("branch", branch.label.0))?;
        }
        debug_assert!(self.branch_count <= MAX_BRANCH_COUNT);
        debug_assert!(self.frames.len() <= MAX_MAPPING_FRAMES);
        Ok(())
    }

    fn finish_path(&mut self) -> Result<(), crate::choreography::ChoreographyFailure> {
        self.push_word("end")?;
        self.terminal_count = self.terminal_count.saturating_add(1);
        Ok(())
    }

    fn push_word(&mut self, word: &str) -> Result<(), crate::choreography::ChoreographyFailure> {
        if self.words.len() >= MAX_QUOTATION_WORDS {
            return Err(crate::choreography::ChoreographyFailure::TypedQuotation);
        }
        self.words
            .push(neural_stream_concatenative_skill_core::Symbol::new(word)?);
        Ok(())
    }

    fn push_indexed(
        &mut self,
        prefix: &str,
        value: u32,
    ) -> Result<(), crate::choreography::ChoreographyFailure> {
        self.push_word(format!("{prefix}-{value}").as_str())
    }

    fn push_frame(
        &mut self,
        frame: Frame<'a>,
    ) -> Result<(), crate::choreography::ChoreographyFailure> {
        if self.frames.len() >= MAX_MAPPING_FRAMES {
            return Err(crate::choreography::ChoreographyFailure::TypedQuotation);
        }
        self.frames.push(frame);
        Ok(())
    }
}

/// Map one Choregraph endpoint to typed concatenative data.
///
/// A choice or offer without a branch, one that would bring the protocol's
/// branches past 256, and a protocol with no terminal path are refused with
/// [`crate::choreography::ChoreographyFailure::TypedQuotation`].
pub fn map_local_protocol(
    local: &choregraph_choreography::LocalProtocolArtifactBody,
) -> Result<super::TypedLocalQuotation, crate::choreography::ChoreographyFailure> {
    let mut state = MappingState::new(&local.protocol);
    while let Some(frame) = state.frames.pop() {
        frame.apply(&mut state)?;
    }
    if state.terminal_count == 0 {
        return Err(crate::choreography::ChoreographyFailure::TypedQuotation);
    }
    debug_assert!(!state.words.is_empty());
    debug_assert!(state.terminal_count > 0);
    Ok(super::TypedLocalQuotation {
        role: local.role.0,
        quotation: neural_stream_concatenative_skill_core::Quotation::new(state.words)?,
        steps: state.steps,
        branch_count: state.branch_count,
        terminal_count: state.terminal_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(
        protocol: choregraph_choreography::LocalProtocol,
    ) -> choregraph_choreography::LocalProtocolArtifactBody {
        choregraph_choreography::LocalProtocolArtifactBody {
            role: choregraph_choreography::RoleId(1),
            role_kind: choregraph_choreography::RoleKind::Native,
            protocol,
        }
    }

    fn send_chain(
        count: u32,
        tail: choregraph_choreography::LocalProtocol,
    ) -> choregraph_choreography::LocalProtocol {
        (0..count).rev().fold(tail, |next, index| {
            choregraph_choreography::LocalProtocol::Send {
                peer: choregraph_choreography::RoleId(2),
                label: choregraph_choreography::LabelId(index),
                payload_tag: choregraph_choreography::PayloadTag(3),
                next: Box::new(next),
            }
        })
    }

    // The quotation word limit accepts exactly 256 words.
    #[test]
    fn quotation_accepts_exactly_256_words() {
        let choice = choregraph_choreography::LocalProtocol::InternalChoice {
            branches: vec![
                choregraph_choreography::LocalProtocolBranch {
                    label: choregraph_choreography::LabelId(1),
                    body: choregraph_choreography::LocalProtocol::End,
                },
                choregraph_choreography::LocalProtocolBranch {
                    label: choregraph_choreography::LabelId(2),
                    body: choregraph_choreography::LocalProtocol::End,
                },
            ],
        };
        let local = artifact(send_chain(62, choice));
        let quotation = map_local_protocol(&local).unwrap();
        assert_eq!(quotation.quotation().words().len(), 256);
        assert_eq!(quotation.branch_count(), 2);
    }

    // The quotation word limit refuses the first word beyond 256.
    #[test]
    fn quotation_rejects_257_words() {
        let local = artifact(send_chain(64, choregraph_choreography::LocalProtocol::End));
        assert_eq!(
            map_local_protocol(&local),
            Err(crate::choreography::ChoreographyFailure::TypedQuotation)
        );
    }

    // Every alternative contributes to the exact branch count.
    #[test]
    fn mapped_branch_count_includes_each_alternative() {
        let choice = choregraph_choreography::LocalProtocol::InternalChoice {
            branches: vec![
                choregraph_choreography::LocalProtocolBranch {
                    label: choregraph_choreography::LabelId(1),
                    body: choregraph_choreography::LocalProtocol::End,
                },
                choregraph_choreography::LocalProtocolBranch {
                    label: choregraph_choreography::LabelId(2),
                    body: choregraph_choreography::LocalProtocol::End,
                },
            ],
        };
        let quotation = map_local_protocol(&artifact(choice)).unwrap();
        assert_eq!(quotation.branch_count(), 2);
    }

    // The mapper must propagate a frame's bounded traversal failure.
    #[test]
    fn mapping_propagates_frame_traversal_failure() {
        let local = artifact(send_chain(64, choregraph_choreography::LocalProtocol::End));
        let mapping = std::panic::catch_unwind(|| map_local_protocol(&local));
        assert!(mapping.is_ok(), "mapping must return a bounded failure");
        assert_eq!(
            mapping.unwrap(),
            Err(crate::choreography::ChoreographyFailure::TypedQuotation)
        );
    }

    fn ends(count: u32) -> Vec<choregraph_choreography::LocalProtocolBranch> {
        (1..=count)
            .map(|label| choregraph_choreography::LocalProtocolBranch {
                label: choregraph_choreography::LabelId(label),
                body: choregraph_choreography::LocalProtocol::End,
            })
            .collect()
    }

    // A choice or offer without a branch has no terminal path. It is refused
    // at the root, and nested under a branch while another path still ends.
    #[test]
    fn empty_choice_and_offer_are_refused() {
        let empty_offer = choregraph_choreography::LocalProtocol::Offer {
            from: choregraph_choreography::RoleId(2),
            branches: Vec::new(),
        };
        let mut nested = ends(1);
        nested.push(choregraph_choreography::LocalProtocolBranch {
            label: choregraph_choreography::LabelId(2),
            body: empty_offer.clone(),
        });
        for protocol in [
            choregraph_choreography::LocalProtocol::InternalChoice {
                branches: Vec::new(),
            },
            empty_offer,
            choregraph_choreography::LocalProtocol::InternalChoice { branches: nested },
        ] {
            assert_eq!(
                map_local_protocol(&artifact(protocol)),
                Err(crate::choreography::ChoreographyFailure::TypedQuotation)
            );
        }
        let offer = map_local_protocol(&artifact(choregraph_choreography::LocalProtocol::Offer {
            from: choregraph_choreography::RoleId(2),
            branches: ends(2),
        }))
        .unwrap();
        assert_eq!(offer.branch_count(), 2);
        assert_eq!(offer.terminal_count(), 2);
    }

    // A choice wider than 256 branches is refused, as a release build already
    // refused it, instead of failing a debug assertion.
    #[test]
    fn choice_wider_than_256_branches_is_refused() {
        let wide = choregraph_choreography::LocalProtocol::InternalChoice {
            branches: ends(257),
        };
        assert_eq!(
            map_local_protocol(&artifact(wide)),
            Err(crate::choreography::ChoreographyFailure::TypedQuotation)
        );
    }
}
