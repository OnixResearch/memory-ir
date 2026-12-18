pub type Trace = std::rc::Rc<std::cell::RefCell<Vec<&'static str>>>;

pub struct Probe {
    pub responses: std::collections::VecDeque<
        Result<super::native_fixture::Evidence, super::native_fixture::PortFailure>,
    >,
    pub trace: Trace,
}

impl neural_stream_memory_ir_shell::materialization::build::ExecutionEvidencePort for Probe {
    fn authenticate(
        &mut self,
        _presented: super::native_fixture::Binding,
    ) -> Result<super::native_fixture::Evidence, super::native_fixture::PortFailure> {
        self.trace.borrow_mut().push("evidence");
        self.responses
            .pop_front()
            .unwrap_or(Err(super::native_fixture::PortFailure::Unavailable))
    }
}

pub struct Reader {
    pub response: Option<
        Result<
            neural_stream_memory_ir_shell::materialization::build::Returned,
            super::native_fixture::PortFailure,
        >,
    >,
    pub trace: Trace,
    pub admitted: Option<neural_stream_memory_ir_core::materialization::build::Authority>,
}

impl neural_stream_memory_ir_shell::materialization::build::ProductReadPort for Reader {
    fn read(
        &mut self,
        permit: &neural_stream_memory_ir_core::materialization::build::ReadPermit,
    ) -> Result<
        neural_stream_memory_ir_shell::materialization::build::Returned,
        super::native_fixture::PortFailure,
    > {
        self.trace.borrow_mut().push("read");
        self.admitted = Some(permit.inspection().authority());
        // A frozen synthetic response independent of the presented permission.
        self.response
            .take()
            .ok_or(super::native_fixture::PortFailure::Unavailable)?
    }
}

pub struct Case {
    pub native: super::native_fixture::Case,
    pub checked: super::native_fixture::Checked,
    pub before: super::native_fixture::Evidence,
    pub after: super::native_fixture::Evidence,
    pub evidence: Probe,
    pub reader: Reader,
    pub trace: Trace,
}

pub fn case() -> super::native_fixture::TestResult<Case> {
    with_products(
        super::native_fixture::case()?,
        [
            b"opaque tensor bytes".to_vec(),
            b"opaque transcript bytes".to_vec(),
        ],
    )
}

pub fn with_products(
    mut native: super::native_fixture::Case,
    payloads: [Vec<u8>; 2],
) -> super::native_fixture::TestResult<Case> {
    assert_eq!(native.observation.products.len(), payloads.len());
    for (product, bytes) in native.observation.products.iter_mut().zip(&payloads) {
        product.artifact_identity =
            mantle_build_contract::Identity::new(format!("b3:{}", blake3::hash(bytes)))
                .map_err(|error| error.to_string())?;
    }
    native.observation.identity = mantle_build_contract::observation_identity(&native.observation);
    let records = native.records()?;
    let mut host = native.host(&records)?;
    let checked = native
        .inspect(&records, &mut host)
        .map_err(|error| format!("{error:?}"))?;
    let mut before = host.response.map_err(|error| format!("{error:?}"))?;
    assert_eq!(checked.binding(), before.binding);
    before.context.authority.now = 103;
    let mut after = before;
    after.context.authority.now = 105;
    let trace = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let evidence = Probe {
        responses: std::collections::VecDeque::from([Ok(before), Ok(after)]),
        trace: std::rc::Rc::clone(&trace),
    };
    let reader = Reader {
        response: Some(Ok(
            neural_stream_memory_ir_shell::materialization::build::Returned {
                scope: native.scope,
                authority_decision: before.context.authority.decision,
                admitted_at: 104,
                products: [
                    neural_stream_memory_ir_core::materialization::build::Role::Tensor,
                    neural_stream_memory_ir_core::materialization::build::Role::Transcript,
                ]
                .into_iter()
                .zip(payloads)
                .map(|(role, bytes)| {
                    neural_stream_memory_ir_shell::materialization::build::ProductBytes {
                        role,
                        bytes,
                        store: native.scope.store,
                        complete: true,
                    }
                })
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| "products")?,
            },
        )),
        trace: std::rc::Rc::clone(&trace),
        admitted: None,
    };
    Ok(Case {
        native,
        checked,
        before,
        after,
        evidence,
        reader,
        trace,
    })
}

impl Case {
    pub fn load(&mut self) -> neural_stream_memory_ir_shell::materialization::build::LoadAttempt {
        neural_stream_memory_ir_shell::materialization::build::load(
            &mut self.evidence,
            &mut self.reader,
            &self.native.plan,
            &self.checked,
        )
    }

    pub fn returned_mut(
        &mut self,
    ) -> super::native_fixture::TestResult<
        &mut neural_stream_memory_ir_shell::materialization::build::Returned,
    > {
        self.reader
            .response
            .as_mut()
            .ok_or("response")?
            .as_mut()
            .map_err(|error| format!("{error:?}"))
    }

    pub fn facts(
        &mut self,
        before: super::native_fixture::Evidence,
        after: super::native_fixture::Evidence,
    ) {
        self.evidence.responses = std::collections::VecDeque::from([Ok(before), Ok(after)]);
    }
}
