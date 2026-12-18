//! Canonical packed Preserves helper for the Lisp-in-AI representation
//! experiment (`research/current/lisp_ai_radar_2609/experiment`).
//!
//! This binary uses only the reviewed, pinned Kamacite adapter path
//! (`kamacite_core::encode_typed_preserves`, and the shell adapter's
//! panic-free `kamacite::codec::decode_untrusted` for other input), so the
//! packed bytes and the corruption classification are produced by the same
//! dependency the repository treats as authoritative for canonical packed
//! Preserves interchange.
//!
//! Subcommands:
//!
//! ```text
//! preserves-tool fixtures
//!     prints "<id>\t<hex>" for each canonical corpus artifact
//! preserves-tool check <id> <hex>
//!     classifies the given packed bytes against the corpus record:
//!     OK:<id>   is byte-identical to the canonical corpus record
//!     DIFF:<id> parses to a valid canonical record with other bytes, even
//!               one that decodes to the corpus value
//!     LOUD:<reason>
//!               fails to parse or is non-canonical
//! ```

const SCHEMA_VERSION: &str = "neural-stream.policy-artifact.v1";
const ROOT_LABEL: &str = "policy";
const NACE_BASE: usize = 50;

/// A bounded, typed policy record used by the experiment corpus.
///
/// The record label is fixed to the lower-case domain name used by the
/// experiment schema. This must stay aligned with `ROOT_LABEL`.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "policy")]
struct Policy {
    id: u64,
    subject: String,
    regions: Vec<String>,
    activities: Vec<String>,
    amount: Option<i64>,
    active: bool,
}

fn corpus() -> Vec<Policy> {
    let pairs: &[(&str, &[&str])] = &[
        ("company-a", &["land-stmk", "land-wien"]),
        ("company-b", &["land-ooe"]),
        ("company-c", &["land-kaernten", "land-tirol", "land-vbg"]),
        ("solo-gmbh", &["land-stmk"]),
        ("org-nonprofit", &["land-wien"]),
        ("tech-ko", &["land-noe"]),
        ("green-energy", &["land-salzburg", "land-tirol"]),
        ("agrifood", &["land-noe", "land-bgld"]),
        ("mobility-sa", &["land-wien", "land-noe"]),
        ("biotech-ag", &["land-ooe", "land-salzburg"]),
        ("logistik-gmbh", &["land-kaernten"]),
        ("retail-eu", &["land-stmk", "land-wien", "land-ooe"]),
    ];
    assert!(!pairs.is_empty(), "the corpus must not be empty");
    assert_eq!(
        pairs.len(),
        12,
        "the corpus size is fixed for the experiment"
    );

    let mut items = Vec::with_capacity(pairs.len());
    for (index, (subject, regions)) in pairs.iter().enumerate() {
        let activity_count = index.saturating_add(1) % 2;
        let activities: Vec<String> = (0..=activity_count)
            .map(|offset| format!("nace-{}", NACE_BASE.saturating_add(offset)))
            .collect();
        items.push(Policy {
            id: index.saturating_add(1) as u64,
            subject: (*subject).to_string(),
            regions: regions.iter().map(|r| (*r).to_string()).collect(),
            activities,
            amount: if index % 3 == 0 {
                Some(1000 * (index.saturating_add(1) as i64))
            } else {
                None
            },
            active: index % 4 != 3,
        });
    }
    assert_eq!(items.len(), pairs.len(), "one record per corpus definition");
    assert!(
        items.iter().all(|item| !item.regions.is_empty()),
        "every record carries at least one region"
    );
    items
}

fn schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: SCHEMA_VERSION,
        root_label: ROOT_LABEL,
    }
}

fn limits() -> kamacite_core::PreservesLimits {
    kamacite_core::PreservesLimits {
        max_input_bytes: 1 << 20,
        max_output_bytes: 1 << 20,
        max_depth: 64,
        max_collection_items: 1024,
        max_atom_bytes: 1 << 16,
        max_values: 4096,
    }
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        out.push(HEX[usize::from(byte >> 4)] as char);
        out.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    out
}

fn from_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for chunk in hex.as_bytes().chunks_exact(2) {
        out.push((hex_digit(chunk[0])? << 4) | hex_digit(chunk[1])?);
    }
    Some(out)
}

/// The value of one lowercase hex digit. `check` documents its bytes as
/// lowercase hex, so an upper-case digit is refused like any other byte.
const fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn encode_fixtures() -> Result<Vec<(u64, String)>, kamacite_core::PreservesCodecError> {
    let mut fixtures = Vec::with_capacity(corpus().len());
    for item in &corpus() {
        let artifact = kamacite_core::encode_typed_preserves(item, schema(), limits())?;
        fixtures.push((item.id, to_hex(&artifact.packed_bytes)));
    }
    Ok(fixtures)
}

fn run_fixtures() -> Result<(), kamacite_core::PreservesCodecError> {
    for (id, hex) in encode_fixtures()? {
        println!("{id}\t{hex}");
    }
    Ok(())
}

/// Classify packed hex against one corpus record, or name the argument that
/// selects no record or no bytes.
fn check(id: u64, hex: &str) -> Result<String, Box<dyn std::error::Error>> {
    let expected = corpus()
        .into_iter()
        .find(|item| item.id == id)
        .ok_or_else(|| format!("policy id {id} is not in the corpus"))?;
    let bytes = from_hex(hex).ok_or_else(|| {
        kamacite_core::PreservesCodecError::Malformed("invalid hex input".to_string())
    })?;
    verdict(&expected, &bytes).map_err(Into::into)
}

/// Classify packed bytes against one corpus record.
///
/// Only the record's own canonical bytes are `OK`. Any other input is decoded
/// without trusting it: a valid canonical policy record is `DIFF`, even when
/// it decodes to the corpus value, and anything else is `LOUD`.
fn verdict(expected: &Policy, bytes: &[u8]) -> Result<String, kamacite_core::PreservesCodecError> {
    let canonical = kamacite_core::encode_typed_preserves(expected, schema(), limits())?;
    if canonical.packed_bytes == bytes {
        return Ok(format!("OK:{}", expected.id));
    }
    let decoded = neural_stream_memory_ir_shell::kamacite::codec::decode_untrusted::<Policy>(
        bytes,
        schema(),
        limits(),
    );
    Ok(match decoded {
        Ok(_) => format!("DIFF:{}", expected.id),
        Err(error) => format!("LOUD:{}", classify(&error)),
    })
}

fn classify(error: &kamacite_core::PreservesCodecError) -> String {
    match error {
        kamacite_core::PreservesCodecError::Malformed(_) => "malformed".to_string(),
        kamacite_core::PreservesCodecError::NonCanonicalPacked => "non-canonical".to_string(),
        kamacite_core::PreservesCodecError::TypedDecode(_) => "typed-decode".to_string(),
        kamacite_core::PreservesCodecError::UnsupportedSchema { .. } => "schema".to_string(),
        kamacite_core::PreservesCodecError::UnsupportedAnnotation => "annotation".to_string(),
        kamacite_core::PreservesCodecError::UnsupportedEmbeddedValue => "embedded".to_string(),
        other => format!("{other:?}"),
    }
}

/// Runtime shell: parse subcommands and execute them. This function stays
/// out of const-eligible paths because both subcommands perform runtime I/O
/// (`println!`), so neither the dispatcher nor the callees are `const fn`.
fn main() {
    let cli = <Cli as clap::Parser>::parse();
    let result: Result<(), Box<dyn std::error::Error>> = match &cli.command {
        Command::Fixtures => run_fixtures().map_err(Into::into),
        Command::Check { id, hex } => check(*id, hex).map(|line| println!("{line}")),
    };
    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

#[derive(clap::Parser)]
#[command(name = "preserves-tool")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand)]
enum Command {
    // The help text is an attribute rather than a doc comment because rustdoc
    // reads "<id>" and "<hex>" as unclosed HTML tags.
    #[command(about = r#"Print canonical packed Preserves fixtures as "<id>\t<hex>""#)]
    Fixtures,
    /// Classify packed bytes against the corpus record with the given id.
    Check {
        /// Corpus record id (1-based).
        id: u64,
        /// Lowercase hex encoding of packed Preserves bytes.
        hex: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    // Corpus identities, activities, and amounts preserve their one-based data.
    #[test]
    fn corpus_keeps_one_based_activity_and_amount_values() {
        let items = corpus();
        assert_eq!(items[0].id, 1);
        assert_eq!(
            items[0].activities,
            vec!["nace-50".to_string(), "nace-51".to_string()]
        );
        assert_eq!(items[0].amount, Some(1000));
    }

    // Canonical fixture generation retains every corpus record in input order.
    #[test]
    fn fixture_encoding_retains_all_twelve_records() {
        let fixtures = encode_fixtures().expect("canonical corpus fixtures encode");
        assert_eq!(fixtures.len(), 12);
        assert_eq!(
            fixtures.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            (1..=12).collect::<Vec<_>>()
        );
    }

    fn first_record_bytes() -> Vec<u8> {
        kamacite_core::encode_typed_preserves(&corpus()[0], schema(), limits())
            .expect("the first corpus record encodes")
            .packed_bytes
    }

    fn edited_first_record(from: &str, to: &str) -> Vec<u8> {
        let text = kamacite_core::encode_typed_preserves(&corpus()[0], schema(), limits())
            .expect("the first corpus record encodes")
            .text_projection;
        assert_eq!(
            text.matches(from).count(),
            1,
            "{from} occurs once in {text}"
        );
        kamacite_core::canonicalize_preserves(
            text.replacen(from, to, 1).as_bytes(),
            kamacite_core::PreservesSyntax::Text,
            schema(),
            limits(),
        )
        .expect("the edited record is canonical Preserves")
        .packed_bytes
    }

    // Only the record's own bytes are OK; another encoding of an equal record is DIFF.
    #[test]
    fn check_is_ok_only_for_the_exact_corpus_bytes() {
        let expected = &corpus()[0];
        assert_eq!(
            verdict(expected, &first_record_bytes()),
            Ok("OK:1".to_string())
        );
        for (from, to) in [
            ("<Some 1000>", "<Some 1000 \"x\">"),
            (
                "[\"land-stmk\", \"land-wien\"]",
                "#{\"land-stmk\", \"land-wien\"}",
            ),
            ("<Some 1000>", "<Some 1001>"),
        ] {
            assert_eq!(
                verdict(expected, &edited_first_record(from, to)),
                Ok("DIFF:1".to_string()),
                "{to}"
            );
        }
    }

    // A length prefix that would overflow the pinned decoder is LOUD, not a panic.
    #[test]
    fn check_reports_an_overflowing_length_prefix_as_malformed() {
        let genuine = first_record_bytes();
        let overflowing = [
            0xb0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
        ];
        let subject = b"\xb1\x09company-a";
        let at = genuine
            .windows(subject.len())
            .position(|window| window == subject)
            .expect("the first record names company-a");
        let mut inside = genuine[..at].to_vec();
        inside.push(0xb1);
        inside.extend_from_slice(&overflowing[1..]);
        inside.extend_from_slice(&genuine[at + 2..]);
        let mut trailing = genuine;
        trailing.push(0);
        for bytes in [overflowing.to_vec(), inside, trailing] {
            assert_eq!(
                verdict(&corpus()[0], &bytes),
                Ok("LOUD:malformed".to_string())
            );
        }
    }

    // Ids outside the corpus, 0 included, are refused by name, and empty input is
    // a LOUD verdict; neither panics.
    #[test]
    fn check_refuses_unknown_ids_and_classifies_empty_input() {
        let genuine = to_hex(&first_record_bytes());
        for id in [0, 13] {
            assert_eq!(
                check(id, &genuine).map_err(|error| error.to_string()),
                Err(format!("policy id {id} is not in the corpus"))
            );
        }
        assert_eq!(
            check(1, "").map_err(|error| error.to_string()),
            Ok("LOUD:malformed".to_string())
        );
        assert_eq!(
            check(1, &genuine).map_err(|error| error.to_string()),
            Ok("OK:1".to_string())
        );
    }

    // Hex decoding accepts lowercase digits only, as the check argument documents.
    #[test]
    fn hex_decoding_refuses_upper_case_digits() {
        assert_eq!(from_hex("09af"), Some(vec![0x09, 0xaf]));
        for refused in ["AB", "aB", "Ab", "0g", "0G"] {
            assert_eq!(from_hex(refused), None, "{refused}");
        }
        let upper = to_hex(&first_record_bytes()).to_uppercase();
        assert_eq!(
            check(1, &upper).map_err(|error| error.to_string()),
            Err("malformed Preserves input: invalid hex input".to_string())
        );
    }

    // Hex encoding retains the high nibble of each byte.
    #[test]
    fn hex_encoding_keeps_the_high_nibble() {
        assert_eq!(to_hex(&[0xab]), "ab");
    }

    // Hex encoding retains the low nibble of each byte.
    #[test]
    fn hex_encoding_keeps_the_low_nibble() {
        assert_eq!(to_hex(&[0xab]), "ab");
    }

    // Hex decoding appends each successfully parsed byte.
    #[test]
    fn hex_decoding_retains_parsed_bytes() {
        assert_eq!(from_hex("ab"), Some(vec![0xab]));
    }

    // Malformed packed inputs retain their stable diagnostic classification.
    #[test]
    fn classifies_malformed_codec_errors() {
        assert_eq!(
            classify(&kamacite_core::PreservesCodecError::Malformed(
                "bad bytes".to_string()
            )),
            "malformed"
        );
    }

    // Non-canonical packed inputs retain their stable diagnostic classification.
    #[test]
    fn classifies_noncanonical_codec_errors() {
        assert_eq!(
            classify(&kamacite_core::PreservesCodecError::NonCanonicalPacked),
            "non-canonical"
        );
    }

    // Typed decode failures retain their stable diagnostic classification.
    #[test]
    fn classifies_typed_decode_codec_errors() {
        assert_eq!(
            classify(&kamacite_core::PreservesCodecError::TypedDecode(
                "wrong type".to_string()
            )),
            "typed-decode"
        );
    }

    // Unsupported schema failures retain their stable diagnostic classification.
    #[test]
    fn classifies_unsupported_schema_codec_errors() {
        assert_eq!(
            classify(&kamacite_core::PreservesCodecError::UnsupportedSchema {
                expected: "policy".to_string(),
                actual: "other".to_string(),
            }),
            "schema"
        );
    }

    // Unsupported annotations retain their stable diagnostic classification.
    #[test]
    fn classifies_unsupported_annotation_codec_errors() {
        assert_eq!(
            classify(&kamacite_core::PreservesCodecError::UnsupportedAnnotation),
            "annotation"
        );
    }

    // Unsupported embedded values retain their stable diagnostic classification.
    #[test]
    fn classifies_unsupported_embedded_value_codec_errors() {
        assert_eq!(
            classify(&kamacite_core::PreservesCodecError::UnsupportedEmbeddedValue),
            "embedded"
        );
    }
}
