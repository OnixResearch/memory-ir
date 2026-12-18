impl<A> super::Executor<A> {
    fn guard(
        &mut self,
        plan: &neural_stream_memory_ir_core::materialization::training::Plan,
        scope: neural_stream_memory_ir_core::materialization::build::Scope,
    ) -> Result<(), crate::materialization::PortFailure> {
        if self.is_spent {
            self.failure = Some(super::Failure::AlreadyUsed);
            return Err(crate::materialization::PortFailure::Unavailable);
        }
        if self.cancellation.load(std::sync::atomic::Ordering::Acquire) {
            return Err(crate::materialization::PortFailure::Cancelled);
        }
        let projected = super::super::project(plan.request()).map_err(|_error| {
            self.failure = Some(super::Failure::Binding);
            crate::materialization::PortFailure::Unavailable
        })?;
        if scope != self.context.target.scope
            || projected.binding != plan.binding()
            || scope.training != plan.binding()
        {
            self.failure = Some(super::Failure::Binding);
            return Err(crate::materialization::PortFailure::Unavailable);
        }
        debug_assert_eq!(scope, self.context.target.scope);
        debug_assert_eq!(plan.binding(), projected.binding);
        Ok(())
    }
}

impl<A: super::super::execution::AdmissionPort> super::Executor<A> {
    fn lease(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::training::execution::Permit,
    ) -> Result<
        (
            neural_stream_memory_ir_core::materialization::training::execution::Permit,
            A::Lease,
        ),
        crate::materialization::PortFailure,
    > {
        self.guard(permit.plan(), permit.facts().scope)?;
        self.is_spent = true;
        let mut lease = self
            .admission
            .acquire(&permit, self.context.target)
            .inspect_err(|error| {
                self.failure = Some(super::Failure::Admission(*error));
            })?;
        let admitted = super::super::execution::InputLease::admission(&lease);
        if admitted.target != self.context.target {
            self.failure = Some(super::Failure::Binding);
            self.completion_failure = super::super::execution::InputLease::complete(
                &mut lease,
                super::super::execution::Completion::Uncertain,
            )
            .err();
            return Err(crate::materialization::PortFailure::Unavailable);
        }
        let facts = admitted.facts;
        let permit =
            match neural_stream_memory_ir_core::materialization::training::execution::refresh(
                permit, facts,
            ) {
                Ok(permit) => permit,
                Err(error) => {
                    self.failure = Some(super::Failure::Policy(error));
                    self.completion_failure = super::super::execution::InputLease::complete(
                        &mut lease,
                        super::super::execution::Completion::NotStarted,
                    )
                    .err();
                    return Err(crate::materialization::PortFailure::Unavailable);
                }
            };
        debug_assert_eq!(facts.scope, self.context.target.scope);
        debug_assert!(self.is_spent);
        Ok((permit, lease))
    }
}

// r[impl parametric_memory.owned_execution]
// r[impl parametric_memory.reuse]
impl<A: super::super::execution::AdmissionPort> super::super::execution::ExecutionPort
    for super::Executor<A>
{
    type Observation = super::Run;

    fn current_facts(
        &mut self,
        plan: &neural_stream_memory_ir_core::materialization::training::Plan,
        scope: neural_stream_memory_ir_core::materialization::build::Scope,
    ) -> Result<
        neural_stream_memory_ir_core::materialization::training::execution::Facts,
        crate::materialization::PortFailure,
    > {
        self.guard(plan, scope)?;
        let admitted = self
            .admission
            .current(plan, self.context.target)
            .inspect_err(|error| {
                self.failure = Some(super::Failure::Admission(*error));
            })?;
        if admitted.target != self.context.target {
            self.failure = Some(super::Failure::Binding);
            return Err(crate::materialization::PortFailure::Unavailable);
        }
        Ok(admitted.facts)
    }

    fn dispatch(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::training::execution::Permit,
    ) -> Result<super::Run, crate::materialization::PortFailure> {
        let (permit, mut lease) = self.lease(permit)?;
        let context = std::sync::Arc::clone(&self.context);
        let selection = &context.selection;
        debug_assert_eq!(selection.required_checks().len(), 1);
        debug_assert_eq!(permit.facts().scope, context.target.scope);
        let request = animus_std::AgentCheckExecutionRequest {
            check: &selection.required_checks()[0],
            registry_hash: selection.registry_hash(),
            selection_hash: selection.selection_hash(),
            policy_hash: selection.policy_hash(),
            final_subject_hash: selection.final_subject_hash(),
        };
        match self
            .host
            .execute_captured_with_cancellation(request, &self.cancellation)
        {
            Ok(capture) => {
                let postcheck = super::super::execution::InputLease::complete(
                    &mut lease,
                    super::super::execution::Completion::Captured,
                );
                Ok(super::Run {
                    context,
                    plan: permit.plan().clone(),
                    admission: permit.facts(),
                    capture,
                    postcheck,
                })
            }
            Err(error) => {
                self.completion_failure = super::super::execution::InputLease::complete(
                    &mut lease,
                    super::super::execution::Completion::Uncertain,
                )
                .err();
                self.failure = Some(super::Failure::Owner(error));
                if error == animus_std_check_exec::ExecutorError::CancelledBeforeSpawn {
                    return Err(crate::materialization::PortFailure::Cancelled);
                }
                Err(crate::materialization::PortFailure::Unavailable)
            }
        }
    }
}
