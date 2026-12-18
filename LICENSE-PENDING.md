# Licensing pending for other material

No public license is granted by this file.

This checkout contains the extracted `rust/memory-ir-*` workspaces, `scripts/`,
and the root documents. Paths named below that fall outside that set describe
the upstream repository from which this tree was extracted and are absent here.

The root `LICENSE` selects `AGPL-3.0-only` for all original,
owner-controlled authored copyrightable work in this repository, only where
the owner controls the grant. This includes original project prose, docs and
Cairn specs; original Steel and historical/training scripts; independently
original RTL; and self-authored fictional/synthetic fixtures, not every file
or every portion of a mixed-origin file. Grant selection neither establishes
ownership nor authorizes publication. Before any release, confirm title,
contributor and prior-agreement obligations, third-party rights, and release
authority.

Licensing and redistribution decisions remain pending for material outside
that original owner-controlled work scope, including:

- trained checkpoints, derived weights, and model assets;
- generated model tables, including `steel/ns_gru_model_data.scm`, distinct
  from original owner-controlled Steel programs;
- inherited or separately sourced hardware RTL, generated netlists, vendor
  board files, and bitstreams, distinct from independently original RTL;
- copied or externally written documentation, external ChatGPT or model
  output, retained PDFs, and downloaded research, distinct from original
  project prose and reports;
- mixed or unreviewed historical snapshots, externally derived material, and
  third-party software
  (including path and Git dependencies). In particular,
  `software/bit_exact_175/rust/src/model_data.rs` holds generated integer
  model-weight constants from historical model material. `rust/ns-port` uses
  that separately scoped crate through a path dependency; its original source
  selection does not clear rights to a combined binary;
- generated records and test fixtures whose underlying material has separate
  or unproven provenance or rights, distinct from self-authored fictional or
  synthetic fixtures containing only original material.

Do not infer an AGPL grant for these excluded portions from their presence in
a source tree, archive, test fixture, or package. Retain applicable third-party
license terms; otherwise treat material without an express grant as all rights
reserved. See `NOTICE.md` for the affirmative owner grant and its boundaries.

Exception: the IcePi SDRAM controller lineage is GPLv3. The unmodified vendor
source and license are under `hardware/boards/icepi_zero/vendor/gplv3/`.
`hardware/rtl/rwkv7_sdram_ctrl.sv` is marked `GPL-3.0-only`. Any distributed
combined board RTL or bitstream that includes it must comply with GPLv3; this
exception does not grant a license for unrelated project material. The
separate IcePi gateware board-file license notice is retained beside that
vendor file.
