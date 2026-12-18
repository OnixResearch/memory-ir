#!/usr/bin/env bash
# Check that every committed derivation-interchange example obeys the
# `derivation-interchange/1` envelope that `docs/derivation-interchange-study.md`
# documents.
#
# The examples are whole envelopes, not fragments: they are what a producer of a
# snapshot/result report would have to emit. The checks here are the ones the
# study names as checkable without trusting either side: the six binding groups
# are present, the outcome is the documented product of the five status axes, a
# refusal or an unsupported question carries no partial answer, every premise or
# edge reference resolves inside the same envelope, explanation truncation is
# distinct from an unfinished analysis, and the boundary is stated.
#
# A run that finds no example fails instead of reporting a vacuous pass.
#
# Usage: scripts/check-derivation-interchange.sh [directory]
#
# Environment:
#   JQ  jq executable (default: jq from PATH)

set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
directory="${1:-$root/docs/derivation-interchange/examples}"

usage() {
  # Print the leading comment block without hardcoding its length.
  awk 'NR == 1 { next } /^#/ { sub(/^# ?/, ""); print; next } { exit }' "$0"
}

if [ "${1:-}" = "-h" ] || [ "${1:-}" = "--help" ]; then
  usage
  exit 0
fi

jq_tool="${JQ:-}"
if [ -n "$jq_tool" ]; then
  # A caller-supplied path is trusted by nothing: check it here so a typo fails
  # with the documented message instead of an exec error mid-example.
  if ! command -v "$jq_tool" >/dev/null 2>&1; then
    echo "JQ is not executable: $jq_tool" >&2
    exit 2
  fi
else
  jq_tool="$(command -v jq || true)"
fi
if [ -z "$jq_tool" ]; then
  echo "no jq executable found: set JQ or install jq" >&2
  exit 2
fi

if [ ! -d "$directory" ]; then
  echo "FAIL interchange: no example directory at $directory" >&2
  exit 1
fi

# One jq program decides one example. Every rule contributes either the name of
# the rule it violates or nothing, so a failure names the first violated rule.
read -r -d '' program <<'JQ' || true
def nonempty: type == "string" and length > 0;
def revision:
  (type == "string" and length > 0)
  or (type == "object" and .status == "unavailable" and (.reason | nonempty));
def derived:
  . as $r
  | if $r.status.failure != null then "error"
    elif $r.status.question == "unsupported" then "unsupported"
    elif $r.status.question == "unavailable" then "unavailable"
    elif $r.status.analysis == "stopped_by_limit" then "exhausted"
    elif $r.status.snapshot == "incomplete" then "incomplete"
    else "complete" end;
def carried: . == "complete" or . == "incomplete" or . == "exhausted";
. as $e
| [
    (if $e.interchange != "derivation-interchange/1" then "interchange version" else empty end),
    (if ($e.boundary | nonempty) | not then "boundary" else empty end),
    (if ($e.snapshot.snapshot_id | nonempty) | not then "snapshot identity" else empty end),
    (if ($e.snapshot.source_revision.status as $s
         | ($s == "recorded") or ($s == "unavailable" and ($e.snapshot.source_revision.reason | nonempty)))
        | not
     then "source revision" else empty end),
    (if ($e.snapshot.scope.kind | nonempty) | not then "scope" else empty end),
    (if ($e.snapshot.epoch.status as $s | $s == "recorded" or $s == "absent") | not
     then "epoch" else empty end),
    (if ($e.snapshot.revisions.fact_schema | revision) | not then "fact schema" else empty end),
    (if ($e.snapshot.revisions.rules | revision) | not then "rule revision" else empty end),
    (if ($e.snapshot.revisions.semantics | revision) | not then "evaluator semantics" else empty end),
    (if ($e.snapshot.completeness.declared as $d
         | ($d == "complete" and $e.snapshot.completeness.reason == null)
           or ($d == "partial" and ($e.snapshot.completeness.reason | nonempty)))
        | not
     then "completeness declaration" else empty end),
    (if ($e.snapshot.relation_inventory | type) != "array" then "relation inventory" else empty end),
    (if ($e.snapshot.relation_inventory
         | all(. as $i
             | ($i.kind | nonempty)
               and ($i.semantics | nonempty)
               and (($i.availability.status == "available"
                     and ($i.availability.fact_count | type == "number" and . >= 0))
                 or ($i.availability.status == "unavailable"
                     and ($i.availability.reason | nonempty)))))
        | not
     then "relation availability" else empty end),
    (if ($e.snapshot.gaps | type) != "array" then "gaps" else empty end),
    (if ($e.request.question.kind | nonempty) | not then "question" else empty end),
    (if ($e.request.admitted_relations | type) != "array" then "admitted relations" else empty end),
    (if ($e.request.admitted_relations | all(nonempty)) | not then "admitted relation name" else empty end),
    (if ($e.request.limits | type) != "object" then "limits" else empty end),
    (if ($e.request.limits | all(. as $v | ($v | type) == "number" and $v >= 0)) | not
     then "limit value" else empty end),
    (if ($e.result.status.analysis as $s | $s == "finished" or $s == "stopped_by_limit") | not
     then "analysis axis" else empty end),
    (if ($e.result.status.snapshot as $s | $s == "complete" or $s == "incomplete") | not
     then "snapshot axis" else empty end),
    (if ($e.result.status.question as $s
         | $s == null or $s == "in_fragment" or $s == "unsupported" or $s == "unavailable") | not
     then "question axis" else empty end),
    (if ($e.result.status.explanation as $s | $s == "complete" or $s == "truncated") | not
     then "explanation axis" else empty end),
    (if ($e.result.status.failure as $f
         | $f == null
           or (($f | type) == "object"
             and (["stale_binding", "binding_mismatch", "evaluator_error", "internal_error"]
                  | index($f.kind))
             and $f.detail != null))
        | not
     then "failure" else empty end),
    (if $e.result.outcome != ($e.result | derived) then "outcome is not the product of the axes" else empty end),
    (if $e.result.status.failure != null then
       (if $e.result.status.question != null then "a refusal evaluated a question" else empty end),
       (if $e.result.answer != null then "a refusal carries an answer" else empty end),
       (if $e.result.derivation != null then "a refusal carries a derivation" else empty end)
     elif ($e.result.outcome == "unsupported" or $e.result.outcome == "unavailable") then
       (if $e.result.answer != null then "an unsupported or unavailable question carries an answer" else empty end),
       (if $e.result.derivation != null then "an unsupported or unavailable question carries a derivation" else empty end)
     else
       (if ($e.result.answer.kind | nonempty) | not then "answer kind" else empty end),
       (if ($e.result.answer.absence_is_a_claim | type) != "boolean" then "absence claim flag" else empty end),
       (if $e.result.derivation.claims_minimal != false then "minimality claim" else empty end),
       (if ($e.result.derivation.nodes | type) != "array" then "derivation nodes" else empty end),
       (if ($e.result.derivation.nodes | all(.id | nonempty)) | not then "derivation node identity" else empty end)
     end),
    ([$e.result.derivation.nodes[]? | .id | tostring]) as $ids
    | (if $e.result.derivation == null then empty
       else
         # A shortened explanation may omit the nodes its kept entries name, so
         # resolution is required only of an untruncated explanation. Truncation
         # itself is checked below either way.
         (if $e.result.derivation.truncated == true then empty
          else
            (if ($e.result.derivation.nodes
                 | all(.premises // [] | all(. as $p | ($ids | index($p | tostring)) != null))) | not
              then "premise does not resolve" else empty end),
            (if $e.result.derivation.selected_edges != null
             then (if ($e.result.derivation.selected_edges
                      | all((.from | tostring) as $a | (.to | tostring) as $b
                          | ($ids | index($a)) != null and ($ids | index($b)) != null)) | not
                   then "selected edge endpoint does not resolve" else empty end)
             else empty end),
            (if $e.result.derivation.closures != null
             then (if ($e.result.derivation.closures
                      | all((.from | tostring) as $a | (.to | tostring) as $b
                          | ($ids | index($a)) != null and ($ids | index($b)) != null)) | not
                   then "closure endpoint does not resolve" else empty end)
             else empty end),
            (if $e.result.answer.occurrences != null
             then (if ($e.result.answer.occurrences
                      | all((.occurrence | tostring) as $o | ($ids | index($o)) != null)) | not
                   then "answered occurrence is not a derivation node" else empty end)
             else empty end)
          end),
         (if $e.result.status.explanation == "truncated" and $e.result.derivation.truncated != true
          then "truncated explanation is not marked" else empty end),
         (if $e.result.status.explanation == "complete" and $e.result.derivation.truncated == true
          then "an untruncated explanation is marked truncated" else empty end),
         (if $e.result.status.analysis == "stopped_by_limit"
             and ($e.result.limit.analysis_stopped != true
               or ($e.result.limit.name | nonempty) | not)
          then "an exhausted analysis names no stopped limit" else empty end),
         (if $e.result.status.analysis == "finished" and $e.result.limit != null
          then "a finished analysis carries a stopped limit" else empty end)
       end)
  ]
| if length == 0 then "ok" else .[0] end
JQ

examples=0
failed=()
for example in "$directory"/*.json; do
  [ -f "$example" ] || continue
  examples=$((examples + 1))
  name="$(basename "$example")"
  if ! "$jq_tool" -e . "$example" >/dev/null 2>&1; then
    echo "FAIL $name: not valid JSON" >&2
    failed+=("$name")
    continue
  fi
  if ! verdict="$("$jq_tool" -r "$program" "$example" 2>&1)"; then
    echo "FAIL $name: check did not run: ${verdict:-no output}" >&2
    failed+=("$name")
    continue
  fi
  if [ "$verdict" != "ok" ]; then
    echo "FAIL $name: $verdict" >&2
    failed+=("$name")
  fi
done

echo
if [ "${#failed[@]}" -ne 0 ]; then
  echo "invalid interchange examples: ${failed[*]}" >&2
  exit 1
fi
if [ "$examples" -eq 0 ]; then
  echo "FAIL interchange: no examples found in $directory" >&2
  exit 1
fi
echo "interchange: $examples examples conform to derivation-interchange/1"
