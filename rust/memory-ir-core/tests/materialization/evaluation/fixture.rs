pub fn rows() -> Vec<neural_stream_memory_ir_core::materialization::evaluation::Row> {
    (0..16)
        .map(|ordinal| {
            let is_positive = ordinal % 8 >= 4;
            let perfect = neural_stream_memory_ir_core::materialization::evaluation::Measurement {
                positive: is_positive,
                brier_millionths: 0,
            };
            neural_stream_memory_ir_core::materialization::evaluation::Row {
                family: [1, 3][ordinal / 8],
                offset_count: neural_stream_memory_ir_contracts_core::ItemCount::from_items(
                    [1, 2, 3, 4][ordinal % 4],
                ),
                positive_label: is_positive,
                no_memory: neural_stream_memory_ir_core::materialization::evaluation::Measurement {
                    positive: true,
                    brier_millionths: 250_000,
                },
                explicit_memory: perfect,
                adapter: perfect,
            }
        })
        .collect()
}

pub fn wrong(
    row: &neural_stream_memory_ir_core::materialization::evaluation::Row,
) -> neural_stream_memory_ir_core::materialization::evaluation::Measurement {
    neural_stream_memory_ir_core::materialization::evaluation::Measurement {
        positive: !row.positive_label,
        brier_millionths: 1_000_000,
    }
}

pub fn score(
    rows: &[neural_stream_memory_ir_core::materialization::evaluation::Row],
) -> Result<
    neural_stream_memory_ir_core::materialization::evaluation::Scored,
    neural_stream_memory_ir_core::materialization::evaluation::Error,
> {
    neural_stream_memory_ir_core::materialization::evaluation::score(
        neural_stream_memory_ir_core::materialization::evaluation::Partition::Development,
        rows,
    )
}

pub fn measure(
    probability: f64,
    label: bool,
) -> Result<
    neural_stream_memory_ir_core::materialization::evaluation::Measurement,
    neural_stream_memory_ir_core::materialization::evaluation::Error,
> {
    neural_stream_memory_ir_core::materialization::evaluation::measure(probability, label)
}
