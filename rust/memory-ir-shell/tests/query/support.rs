pub type TestResult = Result<(), &'static str>;

pub const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(byte))
}

pub fn text(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, &'static str> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", value)
        .map_err(|_error| "text must validate")
}

pub const fn policy() -> neural_stream_memory_ir_query_core::query::Policy {
    neural_stream_memory_ir_query_core::query::Policy {
        identity: identity(40),
        ordering_identity: identity(41),
        max_families: 4,
        max_statuses: 4,
        max_fields: 4,
        max_authority_scopes: 4,
        max_page_items: 8,
        max_total_items: 16,
        max_scan_items: 32,
    }
}

pub fn request() -> Result<neural_stream_memory_ir_query_core::query::Request, &'static str> {
    let scope = text("task:query")?;
    let request = neural_stream_memory_ir_query_core::query::Request {
        repository_identity: identity(1),
        epoch: epoch(2),
        principal_identity: identity(3),
        authority: neural_stream_memory_ir_query_core::query::AuthorityFacts {
            decision_identity: identity(4),
            principal_identity: identity(3),
            can_read: true,
            allowed_scopes: vec![scope.clone()],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            allowed_fields: fields(),
            observed_at: 100,
            valid_until: 200,
        },
        filters: neural_stream_memory_ir_query_core::query::Filters {
            identity: identity(5),
            families: vec![
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            ],
            scope,
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(50),
                until: Some(250),
            },
            statuses: vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Active],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            fields: fields(),
        },
        bounds: neural_stream_memory_ir_query_core::query::Bounds {
            page_items: 2,
            total_items: 8,
        },
        policy_identity: identity(40),
        continuation: None,
        current_time: Some(110),
    };
    debug_assert!(request.authority.can_read);
    debug_assert_eq!(request.policy_identity, policy().identity);
    Ok(request)
}

pub fn fields() -> Vec<neural_stream_memory_ir_query_core::query::Field> {
    vec![
        neural_stream_memory_ir_query_core::query::Field::Identity,
        neural_stream_memory_ir_query_core::query::Field::Metadata,
    ]
}

pub fn proposal(
    scope: &str,
    sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity,
) -> Result<neural_stream_memory_ir_query_core::query::RecallProposal, &'static str> {
    Ok(neural_stream_memory_ir_query_core::query::RecallProposal {
        scope: text(scope)?,
        sensitivity_ceiling: sensitivity,
        fields: fields(),
    })
}

pub fn record(
    name: &str,
    content_byte: u8,
) -> Result<neural_stream_memory_ir_query_core::query::Record, &'static str> {
    Ok(neural_stream_memory_ir_query_core::query::Record {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_error| "artifact id must validate")?,
        content_identity: identity(content_byte),
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        scope: text("task:query")?,
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(75),
            until: Some(225),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
        available_fields: fields(),
    })
}

pub fn records() -> Result<Vec<neural_stream_memory_ir_query_core::query::Record>, &'static str> {
    Ok(vec![
        record("episode-c", 30)?,
        record("episode-a", 10)?,
        record("episode-b", 20)?,
    ])
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Exact,
    Missing,
    Partial,
    Stale,
    Duplicate,
    Corrupt,
}

pub struct Adapter {
    pub mode: Mode,
    pub base_calls: u32,
    pub accelerated_calls: u32,
    pub receipts: Vec<neural_stream_memory_ir_shell::query::Receipt>,
}

impl Adapter {
    pub const fn new(mode: Mode) -> Self {
        Self {
            mode,
            base_calls: 0,
            accelerated_calls: 0,
            receipts: Vec::new(),
        }
    }
}

impl neural_stream_memory_ir_shell::query::RepositoryPort for Adapter {
    fn authoritative_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<
        neural_stream_memory_ir_shell::query::ScanObservation,
        neural_stream_memory_ir_shell::query::OperationFailure,
    > {
        self.base_calls = self.base_calls.saturating_add(1);
        Ok(neural_stream_memory_ir_shell::query::ScanObservation {
            binding: neural_stream_memory_ir_query_core::query::Binding::from_plan(plan),
            records: records().map_err(|_error| {
                neural_stream_memory_ir_shell::query::OperationFailure::Fixture
            })?,
            adapter_identity: identity(60),
            complete: true,
        })
    }

    fn accelerated_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        _kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> Result<
        Option<neural_stream_memory_ir_shell::query::ScanObservation>,
        neural_stream_memory_ir_shell::query::OperationFailure,
    > {
        self.accelerated_calls = self.accelerated_calls.saturating_add(1);
        if self.mode == Mode::Missing {
            return Ok(None);
        }
        let mut values = records()
            .map_err(|_error| neural_stream_memory_ir_shell::query::OperationFailure::Fixture)?;
        let mut binding = neural_stream_memory_ir_query_core::query::Binding::from_plan(plan);
        let mut adapter_identity = identity(61);
        if self.mode == Mode::Partial {
            values.pop();
        } else if self.mode == Mode::Stale {
            binding.epoch = epoch(99);
        } else if self.mode == Mode::Duplicate {
            values.push(values[0].clone());
        } else if self.mode == Mode::Corrupt {
            adapter_identity = identity(0);
        }
        Ok(Some(
            neural_stream_memory_ir_shell::query::ScanObservation {
                binding,
                records: values,
                adapter_identity,
                complete: true,
            },
        ))
    }
}

impl neural_stream_memory_ir_shell::query::ReceiptPort for Adapter {
    fn record(
        &mut self,
        receipt: &neural_stream_memory_ir_shell::query::Receipt,
    ) -> Result<(), neural_stream_memory_ir_shell::query::OperationFailure> {
        self.receipts.push(receipt.clone());
        Ok(())
    }
}
