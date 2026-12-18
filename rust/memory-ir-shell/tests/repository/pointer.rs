const fn content(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(content(byte))
}

#[derive(Default)]
pub struct FakeIo {
    fail_parent_sync: bool,
    collisions_before_created: usize,
    stage_attempts: usize,
    calls: Vec<&'static str>,
}

impl durable_file_publication::shell::PublicationIo for FakeIo {
    fn supports_no_replace(&self) -> bool {
        true
    }

    fn supports_parent_sync(&self) -> bool {
        true
    }

    fn create_stage(
        &mut self,
        _leaf: &str,
        _private_mode: u32,
    ) -> Result<
        durable_file_publication::shell::StageCreateDisposition,
        durable_file_publication::shell::MechanicalIoFailure,
    > {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("stage");
        self.calls = calls;
        self.stage_attempts += 1;
        if self.stage_attempts <= self.collisions_before_created {
            Ok(durable_file_publication::shell::StageCreateDisposition::AlreadyExists)
        } else {
            Ok(durable_file_publication::shell::StageCreateDisposition::Created)
        }
    }

    fn write_all(
        &mut self,
        _bytes: &[u8],
    ) -> Result<(), durable_file_publication::shell::MechanicalIoFailure> {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("write");
        self.calls = calls;
        Ok(())
    }

    fn apply_permissions(
        &mut self,
        _mode: u32,
    ) -> Result<(), durable_file_publication::shell::MechanicalIoFailure> {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("permissions");
        self.calls = calls;
        Ok(())
    }

    fn sync_payload(&mut self) -> Result<(), durable_file_publication::shell::MechanicalIoFailure> {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("payload-sync");
        self.calls = calls;
        Ok(())
    }

    fn rename_stage(
        &mut self,
        _stage_leaf: &str,
        _destination_leaf: &str,
        _replacement: durable_file_publication::core::ReplacementMode,
    ) -> Result<
        durable_file_publication::shell::RenameDisposition,
        durable_file_publication::shell::MechanicalIoFailure,
    > {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("rename");
        self.calls = calls;
        Ok(durable_file_publication::shell::RenameDisposition::Committed)
    }

    fn sync_parent(&mut self) -> Result<(), durable_file_publication::shell::MechanicalIoFailure> {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("parent-sync");
        self.calls = calls;
        if self.fail_parent_sync {
            Err(durable_file_publication::shell::MechanicalIoFailure)
        } else {
            Ok(())
        }
    }

    fn cleanup_stage(
        &mut self,
        _stage_leaf: &str,
    ) -> Result<(), durable_file_publication::shell::MechanicalIoFailure> {
        let mut calls = Vec::from(self.calls.as_slice());
        calls.push("cleanup");
        self.calls = calls;
        Ok(())
    }
}

struct Names;

impl durable_file_publication::shell::StageNameSource for Names {
    fn next_stage_leaf(&mut self) -> String {
        ".active-epoch.stage-01".to_string()
    }
}

#[derive(Default)]
struct SequenceNames {
    next: usize,
}

impl durable_file_publication::shell::StageNameSource for SequenceNames {
    fn next_stage_leaf(&mut self) -> String {
        let leaf = format!(".active-epoch.stage-{:02}", self.next);
        self.next += 1;
        leaf
    }
}

fn request() -> neural_stream_memory_ir_store_core::store::PublicationRequest {
    neural_stream_memory_ir_store_core::store::PublicationRequest {
        epoch: epoch(23),
        authority_decision_identity: content(40),
    }
}

#[test]
fn durable_one_file_adapter_observes_parent_sync() -> Result<(), &'static str> {
    let mut io = FakeIo::default();
    let mut names = Names;
    let observation =
        neural_stream_memory_ir_shell::commit::publish_with(&mut io, &mut names, request())
            .map_err(|_error| "durable pointer publication must classify")?;
    assert_eq!(
        observation.phase,
        neural_stream_memory_ir_store_core::store::ObservedPhase::Published
    );
    assert!(observation.durability_observed);
    assert_eq!(observation.epoch, epoch(23));
    assert_eq!(
        io.calls,
        [
            "stage",
            "write",
            "permissions",
            "payload-sync",
            "rename",
            "parent-sync"
        ]
    );
    Ok(())
}

#[test]
fn uncertain_parent_sync_makes_no_active_epoch_claim() -> Result<(), &'static str> {
    let mut io = FakeIo {
        fail_parent_sync: true,
        ..FakeIo::default()
    };
    let mut names = Names;
    let observation =
        neural_stream_memory_ir_shell::commit::publish_with(&mut io, &mut names, request())
            .map_err(|_error| "uncertain publication must classify")?;
    assert_eq!(
        observation.phase,
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain
    );
    assert!(!observation.durability_observed);
    assert_eq!(observation.epoch, epoch(23));
    assert_eq!(io.calls.last(), Some(&"parent-sync"));
    Ok(())
}

// Rule: a request naming the absent epoch, or the absent authority decision,
// is refused before any file effect; the same request with both present
// publishes.
#[test]
fn absent_epoch_or_decision_is_refused_before_any_file_effect() -> Result<(), &'static str> {
    let mut no_epoch = request();
    no_epoch.epoch = epoch(0);
    let mut no_decision = request();
    no_decision.authority_decision_identity = content(0);
    for refused in [no_epoch, no_decision] {
        let mut io = FakeIo::default();
        let mut names = Names;
        assert_eq!(
            neural_stream_memory_ir_shell::commit::publish_with(&mut io, &mut names, refused),
            Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::DurablePublication)
        );
        assert!(io.calls.is_empty());
    }
    let mut io = FakeIo::default();
    let mut names = Names;
    let observation =
        neural_stream_memory_ir_shell::commit::publish_with(&mut io, &mut names, request())
            .map_err(|_error| "a present epoch and decision must publish")?;
    assert_eq!(
        (observation.epoch, observation.phase),
        (
            epoch(23),
            neural_stream_memory_ir_store_core::store::ObservedPhase::Published
        )
    );
    assert_eq!(io.calls.first(), Some(&"stage"));
    Ok(())
}

// Rule: publication retries a colliding stage name through the fourth attempt.
#[test]
fn pointer_collision_retries_through_fourth_stage_name() -> Result<(), &'static str> {
    let mut io = FakeIo {
        collisions_before_created: 3,
        ..FakeIo::default()
    };
    let mut names = SequenceNames::default();
    let observation =
        neural_stream_memory_ir_shell::commit::publish_with(&mut io, &mut names, request())
            .map_err(|_error| "the fourth stage candidate must publish")?;
    assert_eq!(
        observation.phase,
        neural_stream_memory_ir_store_core::store::ObservedPhase::Published
    );
    assert_eq!(observation.epoch, epoch(23));
    assert_eq!(io.stage_attempts, 4);
    Ok(())
}

// Rule: publication stops after exactly four colliding stage names.
#[test]
fn pointer_collision_exhaustion_stops_after_four_attempts() -> Result<(), &'static str> {
    let mut io = FakeIo {
        collisions_before_created: 4,
        ..FakeIo::default()
    };
    let mut names = SequenceNames::default();
    let observation =
        neural_stream_memory_ir_shell::commit::publish_with(&mut io, &mut names, request())
            .map_err(|_error| "collision exhaustion must be classified")?;
    assert_eq!(
        observation.phase,
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed
    );
    assert_eq!([observation.durability_observed], [false]);
    assert_eq!(io.stage_attempts, 4);
    Ok(())
}
