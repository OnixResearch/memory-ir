pub(super) fn membership(record: &[u8]) -> Result<Vec<&str>, super::Error> {
    let text = std::str::from_utf8(record).map_err(|_error| super::Error::Record)?;
    let path = text
        .strip_prefix("0::/")
        .and_then(|value| value.strip_suffix('\n'))
        .ok_or(super::Error::Record)?;
    if path.is_empty() {
        return Ok(Vec::new());
    }
    let parts = path.split('/').collect::<Vec<_>>();
    if parts.len() > 64
        || parts.iter().any(|part| {
            part.is_empty() || *part == "." || *part == ".." || part.chars().any(char::is_control)
        })
    {
        return Err(super::Error::Record);
    }
    Ok(parts)
}

pub(super) fn maximum(record: &[u8]) -> Result<Option<u64>, super::Error> {
    if record == b"max\n" {
        return Ok(None);
    }
    let digits = record.strip_suffix(b"\n").ok_or(super::Error::Record)?;
    if digits.is_empty()
        || !digits.iter().all(u8::is_ascii_digit)
        || (digits.len() > 1 && digits[0] == b'0')
    {
        return Err(super::Error::Record);
    }
    let text = std::str::from_utf8(digits).map_err(|_error| super::Error::Record)?;
    text.parse::<u64>()
        .map(Some)
        .map_err(|_error| super::Error::Record)
}

pub(super) fn process_present(record: &[u8], process_id: u32) -> Result<(), super::Error> {
    let mut is_seen = false;
    for line in record.split_inclusive(|byte| *byte == b'\n') {
        let value = maximum(line)?.ok_or(super::Error::Record)?;
        let value = u32::try_from(value).map_err(|_error| super::Error::Record)?;
        if value == process_id {
            if is_seen {
                return Err(super::Error::MembershipMismatch);
            }
            is_seen = true;
        }
    }
    if !is_seen {
        return Err(super::Error::MembershipMismatch);
    }
    Ok(())
}

pub(super) fn identity(
    records: [&[u8]; 2],
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
    if records[0] != records[1] {
        return Err(super::Error::MembershipChanged);
    }
    Ok(
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(records[0]).as_bytes(),
        ),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn process_list_binds_the_opened_group_to_the_observer() {
        assert_eq!(super::process_present(b"1\n42\n93\n", 42), Ok(()));
        assert_eq!(
            super::process_present(b"1\n93\n", 42),
            Err(crate::materialization::build::memory::Error::MembershipMismatch)
        );
        assert_eq!(
            super::process_present(b"42\n42\n", 42),
            Err(crate::materialization::build::memory::Error::MembershipMismatch)
        );
        assert_eq!(
            super::process_present(b"42\nmax\n", 42),
            Err(crate::materialization::build::memory::Error::Record)
        );
        assert_eq!(
            super::process_present(b"42\n4294967296\n", 42),
            Err(crate::materialization::build::memory::Error::Record)
        );
    }

    #[test]
    fn membership_identity_requires_matching_samples() {
        let record = b"0::/example.service\n";
        let identity = super::identity([record, record]).unwrap();
        assert_eq!(identity.digest_bytes(), *blake3::hash(record).as_bytes());
        assert_eq!(
            super::identity([record, b"0::/other.service\n"]),
            Err(crate::materialization::build::memory::Error::MembershipChanged)
        );
    }

    #[test]
    fn limits_keep_zero_finite_and_unlimited_distinct() {
        assert_eq!(super::maximum(b"0\n"), Ok(Some(0)));
        assert_eq!(super::maximum(b"134217728\n"), Ok(Some(134_217_728)));
        assert_eq!(super::maximum(b"max\n"), Ok(None));
        assert_eq!(
            super::maximum(b"18446744073709551615\n"),
            Ok(Some(u64::MAX))
        );
    }

    #[test]
    fn rejects_noncanonical_or_overflow_limits() {
        for record in [
            "",
            "max",
            "MAX\n",
            "01\n",
            "+1\n",
            "-1\n",
            "1 \n",
            "1\n2\n",
            "18446744073709551616\n",
        ] {
            assert_eq!(
                super::maximum(record.as_bytes()),
                Err(crate::materialization::build::memory::Error::Record)
            );
        }
        assert_eq!(
            super::maximum(&[255, 10]),
            Err(crate::materialization::build::memory::Error::Record)
        );
    }

    #[test]
    fn accepts_root_and_nested_membership() {
        assert_eq!(super::membership(b"0::/\n"), Ok(Vec::new()));
        assert_eq!(
            super::membership(b"0::/user.slice/job.service\n"),
            Ok(vec!["user.slice", "job.service"])
        );
    }

    // Pins the inclusive 64-component procfs membership bound.
    #[test]
    fn membership_accepts_sixty_four_components_only() {
        let make_record = |count: usize| {
            format!(
                "0::/{}\n",
                std::iter::repeat_n("unit", count)
                    .collect::<Vec<_>>()
                    .join("/")
            )
        };
        assert_eq!(
            super::membership(make_record(64).as_bytes()).unwrap().len(),
            64
        );
        assert_eq!(
            super::membership(make_record(65).as_bytes()),
            Err(crate::materialization::build::memory::Error::Record)
        );
    }

    #[test]
    fn rejects_traversal_and_ambiguous_membership() {
        for record in [
            "",
            "0::/",
            "1:memory:/\n",
            "0::/../job\n",
            "0::/./job\n",
            "0::/a//b\n",
            "0::/a/\n",
            "0::/a\n0::/b\n",
            "0::/a\0b\n",
        ] {
            assert_eq!(
                super::membership(record.as_bytes()),
                Err(crate::materialization::build::memory::Error::Record)
            );
        }
        let excessive = format!("0::/{}\n", vec!["x"; 65].join("/"));
        assert_eq!(
            super::membership(excessive.as_bytes()),
            Err(crate::materialization::build::memory::Error::Record)
        );
    }
}
