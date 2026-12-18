#[derive(serde::Serialize)]
pub(super) struct Facts {
    repository_parent: String,
    input_manifest: String,
    raw_order: Vec<u16>,
    raw_artifacts: Vec<String>,
    input_children: Vec<InputChildFacts>,
}

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum InputChildFacts {
    Raw {
        artifact: String,
        leaf: u16,
        recorded_minute: i64,
        valid_minute: i64,
    },
    Summary {
        artifact: String,
        node_epoch: String,
        content: String,
        manifest: String,
        first_leaf: u16,
        last_leaf: u16,
    },
}

impl From<neural_stream_memory_ir_core::summary_zoom::generation::Record> for Facts {
    fn from(record: neural_stream_memory_ir_core::summary_zoom::generation::Record) -> Self {
        Self {
            repository_parent: super::hex(
                record.repository_parent.content_identity().digest_bytes(),
            ),
            input_manifest: super::hex(record.input_manifest.digest_bytes()),
            raw_order: record.raw_order,
            raw_artifacts: record.raw_artifacts,
            input_children: record
                .input_children
                .into_iter()
                .map(InputChildFacts::from)
                .collect(),
        }
    }
}

impl From<neural_stream_memory_ir_core::summary_zoom::generation::InputChild> for InputChildFacts {
    fn from(value: neural_stream_memory_ir_core::summary_zoom::generation::InputChild) -> Self {
        match value {
            neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
                artifact,
                leaf,
                recorded_minute,
                valid_minute,
            } => Self::Raw {
                artifact,
                leaf,
                recorded_minute,
                valid_minute,
            },
            neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Summary {
                artifact,
                node_epoch,
                content,
                manifest,
                first_leaf,
                last_leaf,
            } => Self::Summary {
                artifact,
                node_epoch: super::hex(node_epoch.content_identity().digest_bytes()),
                content: super::hex(content.digest_bytes()),
                manifest: super::hex(manifest.digest_bytes()),
                first_leaf,
                last_leaf,
            },
        }
    }
}
