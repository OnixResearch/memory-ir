//! Versioned actual child identities in a generated candidate's input.

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub(super) enum Wire {
    Raw {
        artifact: String,
        leaf: u16,
        recorded_minute: i64,
        valid_minute: i64,
    },
    Summary {
        artifact: String,
        node_epoch: [u8; 32],
        content: [u8; 32],
        manifest: [u8; 32],
        first_leaf: u16,
        last_leaf: u16,
    },
}

#[derive(serde::Serialize)]
enum Ref<'a> {
    Raw {
        artifact: &'a str,
        leaf: u16,
        recorded_minute: i64,
        valid_minute: i64,
    },
    Summary {
        artifact: &'a str,
        node_epoch: [u8; 32],
        content: [u8; 32],
        manifest: [u8; 32],
        first_leaf: u16,
        last_leaf: u16,
    },
}

pub(super) struct Seq<'a>(
    pub(super) &'a [neural_stream_memory_ir_core::summary_zoom::generation::InputChild],
);

pub(super) fn is_empty(value: &Seq<'_>) -> bool {
    value.0.is_empty()
}

impl serde::Serialize for Seq<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for child in self.0 {
            let wire = match child {
                neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
                    artifact,
                    leaf,
                    recorded_minute,
                    valid_minute,
                } => Ref::Raw {
                    artifact,
                    leaf: *leaf,
                    recorded_minute: *recorded_minute,
                    valid_minute: *valid_minute,
                },
                neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Summary {
                    artifact,
                    node_epoch,
                    content,
                    manifest,
                    first_leaf,
                    last_leaf,
                } => Ref::Summary {
                    artifact,
                    node_epoch: node_epoch.content_identity().digest_bytes(),
                    content: content.digest_bytes(),
                    manifest: manifest.digest_bytes(),
                    first_leaf: *first_leaf,
                    last_leaf: *last_leaf,
                },
            };
            seq.serialize_element(&wire)?;
        }
        seq.end()
    }
}

impl Wire {
    pub(super) fn into_input(
        self,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::generation::InputChild,
        super::super::super::model::Error,
    > {
        if let Self::Raw {
            artifact,
            leaf,
            recorded_minute,
            valid_minute,
        } = self
        {
            Ok(
                neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
                    artifact,
                    leaf,
                    recorded_minute,
                    valid_minute,
                },
            )
        } else if let Self::Summary {
            artifact,
            node_epoch,
            content,
            manifest,
            first_leaf,
            last_leaf,
        } = self
        {
            Ok(
                neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Summary {
                    artifact,
                    node_epoch:
                        neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                                node_epoch,
                            ),
                        ),
                    content: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                        content,
                    ),
                    manifest: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                        manifest,
                    ),
                    first_leaf,
                    last_leaf,
                },
            )
        } else {
            Err(super::super::super::model::Error::Binding)
        }
    }
}

#[cfg(test)]
mod tests {
    struct FailElementWrite {
        opened: bool,
    }

    impl std::io::Write for FailElementWrite {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if !self.opened && bytes == b"[" {
                self.opened = true;
                Ok(bytes.len())
            } else if self.opened && bytes == b"]" {
                Ok(bytes.len())
            } else {
                Err(std::io::Error::other(
                    "deterministic element serializer failure",
                ))
            }
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    // Pins propagation of an input-child element serialization failure.
    #[test]
    fn child_sequence_propagates_element_failure() {
        let children = [
            neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
                artifact: "source-a".to_string(),
                leaf: 0,
                recorded_minute: 10,
                valid_minute: 10,
            },
        ];
        let mut serializer = serde_json::Serializer::new(FailElementWrite { opened: false });
        let result = serde::Serialize::serialize(&super::Seq(&children), &mut serializer);
        assert_eq!(
            result.expect_err("child element write fails").classify(),
            serde_json::error::Category::Io
        );
    }
}
