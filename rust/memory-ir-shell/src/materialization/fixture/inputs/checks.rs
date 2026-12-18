//! Bounded corruption, short-serve, and write rejection checks.

use crate::materialization::ports::TensorStorePort;

/// Observe the bounded corruption and rejection controls.
pub fn corruption_controls(
    host: &mut super::super::PilotHost,
    tensor: &[u8],
    transcript: &[u8],
    corpus: &[super::Retained],
    final_rows: &[super::FrozenRow],
) -> Vec<super::super::Control> {
    let mut controls = product_rejections(tensor, transcript);
    controls.extend(cohort_rejections(corpus, final_rows));
    if let Some(short_serve) = short_serve_control(host) {
        controls.push(short_serve);
    }
    assert!(controls.len() >= 10);
    debug_assert!(controls.iter().all(|row| !row.name.is_empty()));
    controls
}

/// Whether changed complete-product bytes are refused.
fn product_rejections(tensor: &[u8], transcript: &[u8]) -> Vec<super::super::Control> {
    let text = String::from_utf8_lossy(tensor).to_string();
    let is_truncated =
        super::rejects_products(&tensor[..tensor.len().saturating_sub(2)], transcript);
    let is_reshaped =
        super::rejects_products(text.replace("shape=2", "shape=3").as_bytes(), transcript);
    let mut excessive_parameter = text.clone();
    if let Some(weight_start) = excessive_parameter.rfind("weight,bias\n") {
        excessive_parameter.replace_range(weight_start.., "weight,bias\n1000001.5\n0.0\n");
    }
    let is_excessive = super::rejects_products(excessive_parameter.as_bytes(), transcript);
    let transcript_text = String::from_utf8_lossy(transcript).to_string();
    let last_error = transcript_text
        .lines()
        .last()
        .and_then(|line| line.rsplit_once(' '))
        .map(|(_prefix, error)| error.to_string());
    let is_boundary = match last_error {
        Some(error) => {
            let changed = transcript_text.replace(&format!(" {error}"), " 0.000001");
            super::rejects_products(tensor, changed.as_bytes())
        }
        None => false,
    };
    let is_changed_steps = super::rejects_products(
        tensor,
        transcript_text.replace("steps=200", "steps=199").as_bytes(),
    );
    let rows = vec![
        super::super::control("truncated-tensor-rejected", is_truncated),
        super::super::control("changed-tensor-shape-rejected", is_reshaped),
        super::super::control("excessive-parameter-rejected", is_excessive),
        super::super::control("referee-boundary-rejected", is_boundary),
        super::super::control("changed-step-count-rejected", is_changed_steps),
    ];
    assert_eq!(rows.len(), 5);
    debug_assert!(rows.iter().all(|row| !row.name.is_empty()));
    rows
}

/// Whether changed corpus rows and held-out cohorts are refused.
fn cohort_rejections(
    corpus: &[super::Retained],
    final_rows: &[super::FrozenRow],
) -> Vec<super::super::Control> {
    let mut wrong_label = corpus.to_vec();
    let mut drifted = corpus.to_vec();
    let mut wrong_family = final_rows.to_vec();
    if let Some(first) = wrong_label.first_mut() {
        first.positive_label = !first.positive_label;
    }
    if let Some(first) = drifted.first_mut() {
        first.scalar += 1e-3;
    }
    if let Some(first) = wrong_family.first_mut() {
        first.family = 0;
    }
    let mut reordered = final_rows.to_vec();
    reordered.swap(0, 1);
    let rows = vec![
        super::super::control(
            "wrong-corpus-label-rejected",
            super::rejects_dataset(&wrong_label),
        ),
        super::super::control(
            "drifted-magnitude-rejected",
            super::rejects_dataset(&drifted),
        ),
        super::super::control(
            "changed-partition-family-rejected",
            super::rejects_cohort(super::Partition::Final, &wrong_family),
        ),
        super::super::control(
            "reordered-partition-rows-rejected",
            super::rejects_cohort(super::Partition::Final, &reordered),
        ),
        super::super::control(
            "unknown-partition-rejected",
            super::rejects_partition(super::Partition::Unknown),
        ),
    ];
    assert_eq!(rows.len(), 5);
    debug_assert!(!reordered.is_empty());
    rows
}

/// Whether the injected store refuses a short complete-product read.
fn short_serve_control(host: &mut super::super::PilotHost) -> Option<super::super::Control> {
    let reported_bytes = host.reported_tensor_bytes()?;
    let is_refused = host
        .serve(
            crate::materialization::ports::ProductRole::Tensor,
            reported_bytes.saturating_add(1),
        )
        .is_err();
    Some(super::super::control("short-serve-refused", is_refused))
}

/// Exercise the write side of the tensor store inside a private directory.
pub fn write_control(output_directory: &std::path::Path) -> bool {
    let mut host = super::super::PilotHost::new(super::super::Artifacts {
        pilot: output_directory.join("unused-pilot.txt"),
        tensor: output_directory.join("unused-tensor.txt"),
        transcript: output_directory.join("unused-transcript.txt"),
        output: output_directory.to_path_buf(),
    });
    let complete = host.write(
        crate::materialization::ports::ProductRole::Tensor,
        "NEURAL_SCALAR_TENSOR_V1\n",
    );
    let oversized = host.write(
        crate::materialization::ports::ProductRole::Transcript,
        &"x".repeat(16_385),
    );
    assert!(oversized.is_err());
    complete.is_ok_and(|product| product.bytes == 24)
}
