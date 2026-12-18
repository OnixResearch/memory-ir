# Synthetic scalar format fixture

`tensor.fixture` and `transcript.fixture` come from `steel/tests/scalar-fixture.scm` with the pinned Steel interpreter. They contain fabricated ordinary test values, not trained parameters or execution evidence.

The source renders 200 identical synthetic step observations. It never calls `scalar-train`. The mandatory Steel controls compare both complete fixture files with fresh rendering. Rust decodes the unchanged producer bytes and applies its domain checks.

No native issuer, held-out result, production key, or promotion permit is present.
