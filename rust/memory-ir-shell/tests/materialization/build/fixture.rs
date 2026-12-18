pub type TestResult<T = ()> = super::training_fixtures::TestResult<T>;
pub type Binding = neural_stream_memory_ir_core::materialization::build::RecordBinding;
pub type Evidence = neural_stream_memory_ir_core::materialization::build::RecordEvidence;
pub type Error = neural_stream_memory_ir_shell::materialization::build::Error;
pub type Plan = neural_stream_memory_ir_core::materialization::training::Plan;
pub type Scope = neural_stream_memory_ir_core::materialization::build::Scope;
pub type Checked = neural_stream_memory_ir_shell::materialization::build::Checked;
pub type DomainError = neural_stream_memory_ir_core::materialization::build::Error;
pub type PortFailure = neural_stream_memory_ir_shell::materialization::PortFailure;

pub struct Case {
    pub plan: Plan,
    pub scope: Scope,
    pub request: mantle_build_contract::BuildRequest,
    pub observation: mantle_build_contract::BuildObservation,
}

pub struct Records {
    pub request: Vec<u8>,
    pub observation: Vec<u8>,
}

impl Records {
    pub fn input(&self) -> neural_stream_memory_ir_shell::materialization::build::Input<'_> {
        neural_stream_memory_ir_shell::materialization::build::Input {
            request: &self.request,
            observation: &self.observation,
        }
    }
}

pub struct Host {
    pub response: Result<Evidence, PortFailure>,
    pub calls: Vec<Binding>,
}

impl neural_stream_memory_ir_shell::materialization::build::ExecutionEvidencePort for Host {
    fn authenticate(&mut self, presented: Binding) -> Result<Evidence, PortFailure> {
        // A frozen synthetic response, not authentication and not a query echo.
        self.calls.push(presented);
        self.response
    }
}

pub fn digest(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

pub fn identity(
    value: &mantle_build_contract::Identity,
) -> TestResult<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let hex = value
        .as_str()
        .strip_prefix(mantle_build_contract::BLAKE3_PREFIX)
        .ok_or("identity prefix")?;
    let hash = blake3::Hash::from_hex(hex).map_err(|error| format!("{error:?}"))?;
    Ok(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*hash.as_bytes()))
}

pub fn case() -> TestResult<Case> {
    let request = super::training_fixtures::admit(super::training_fixtures::draft()?)?;
    let projection = neural_stream_memory_ir_shell::materialization::training::project(&request)
        .map_err(|error| format!("{error:?}"))?;
    let facts = super::training_fixtures::facts(&request, projection.binding);
    let plan = neural_stream_memory_ir_core::materialization::training::plan(
        request,
        projection.binding,
        facts,
    )
    .map_err(|error| format!("{error:?}"))?;
    let owner = super::owner::fixture().map_err(|error| error.to_string())?;
    let mut request = owner.request;
    let labels =
        ["tensor", "transcript"].map(|value| mantle_build_contract::Label::new(value.to_owned()));
    request.required_products = labels
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    request.identity = mantle_build_contract::request_identity(&request);
    let mut observation = owner.success;
    assert_eq!(observation.products.len(), 2);
    for (product, label) in observation
        .products
        .iter_mut()
        .zip(&request.required_products)
    {
        product.name = label.clone();
        product.store_identity = observation.store_identity.clone();
    }
    observation.request_identity = request.identity.clone();
    observation.identity = mantle_build_contract::observation_identity(&observation);
    let scope = Scope {
        training: plan.binding(),
        invocation: identity(&request.identity)?,
        executable: super::training_fixtures::id(52),
        builder: identity(&observation.builder_identity)?,
        worker: identity(&observation.worker_identity)?,
        store: identity(&observation.store_identity)?,
    };
    assert_eq!(scope.training, projection.binding);
    Ok(Case {
        plan,
        scope,
        request,
        observation,
    })
}

impl Case {
    pub fn records(&self) -> TestResult<Records> {
        Ok(Records {
            request: serde_json::to_vec(&self.request).map_err(|error| error.to_string())?,
            observation: serde_json::to_vec(&self.observation)
                .map_err(|error| error.to_string())?,
        })
    }

    pub fn host(&self, bytes: &Records) -> TestResult<Host> {
        let draft = self.plan.request().bindings();
        let binding = Binding {
            training: self.plan.binding(),
            invocation: identity(&self.request.identity)?,
            observation: identity(&self.observation.identity)?,
            request_record: digest(&bytes.request),
            observation_record: digest(&bytes.observation),
        };
        Ok(Host {
            response: Ok(Evidence {
                binding,
                product_kind:
                    neural_stream_memory_ir_core::materialization::build::IdentityKind::OpaqueBytes,
                context: neural_stream_memory_ir_core::materialization::build::Context {
                    witness: Some(
                        neural_stream_memory_ir_core::materialization::build::Witness {
                            scope: self.scope,
                            build: draft.build,
                            outputs: draft.output,
                            limits: draft.limits,
                            inputs_verified: true,
                            observation: binding.observation,
                            receipt: super::training_fixtures::id(57),
                        },
                    ),
                    authority: neural_stream_memory_ir_core::materialization::build::Authority {
                        scope: self.scope,
                        profile: draft.services.authority_scope,
                        decision: super::training_fixtures::id(58),
                        allowed: true,
                        observed_at: 100,
                        now: 100,
                        valid_until: 110,
                    },
                },
            }),
            calls: Vec::new(),
        })
    }

    pub fn inspect(&self, bytes: &Records, host: &mut Host) -> Result<Checked, Error> {
        neural_stream_memory_ir_shell::materialization::build::inspect(
            host,
            &self.plan,
            self.scope,
            bytes.input(),
        )
    }
}
