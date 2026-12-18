use super::*;

#[test]
fn witnessed_source_revision_must_match_final_report_and_current_checkout() {
    let report = serde_json::json!({"source_commit": "selected"});
    assert!(
        source_matches(
            SourceSeals {
                current: "selected",
                witnessed: "selected"
            },
            &report
        )
        .is_ok()
    );
    assert!(
        source_matches(
            SourceSeals {
                current: "changed",
                witnessed: "selected"
            },
            &report
        )
        .is_err()
    );
    assert!(
        source_matches(
            SourceSeals {
                current: "selected",
                witnessed: "changed"
            },
            &report
        )
        .is_err()
    );
}

#[test]
fn physical_final_window_and_three_partition_startup_bound_are_mandatory() {
    let observed = |model_store| StartupObservation {
        model_store: std::path::Path::new(model_store),
        interval: Interval {
            startup_ns: 100,
            started: 401,
            completed: 601,
        },
    };
    let window = |previous_startup_ns, selection_completed_wall_unix_ns| CampaignTime {
        previous_startup_ns,
        selection_completed_wall_unix_ns,
        now_wall_unix_ns: 602,
    };
    assert_eq!(
        campaign_startup_observed(
            observed("/"),
            std::path::Path::new("/"),
            window(719_999_999_900, 400)
        )
        .expect("startup at frozen bound"),
        720_000_000_000
    );
    assert!(
        campaign_startup_observed(
            observed("/"),
            std::path::Path::new("/"),
            window(719_999_999_901, 400)
        )
        .is_err()
    );
    assert!(
        campaign_startup_observed(observed("/"), std::path::Path::new("/"), window(0, 401))
            .is_err()
    );
    assert!(
        campaign_startup_observed(
            observed("/different-import"),
            std::path::Path::new("/"),
            window(0, 400)
        )
        .is_err()
    );
    assert!(super::super::checks::observed_after_readback(&|| Ok(601), 602).is_err());
    assert_eq!(
        super::super::checks::observed_after_readback(&|| Ok(603), 602).expect("forward clock"),
        603
    );
}
