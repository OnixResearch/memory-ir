//! Immutable committed inputs of all four predecessor studies.

#[derive(Clone, Copy)]
pub(super) struct Input {
    pub(super) commit: &'static str,
    pub(super) tree: &'static str,
    pub(super) cohort: &'static str,
    pub(super) blob: &'static str,
    pub(super) sha256: &'static str,
    pub(super) length_bytes: usize,
}

pub(super) const INPUTS: [Input; 4] = [
    Input {
        commit: "7dfe74a4db4d57578cf5283589e01884fca8def6",
        tree: "8ab72ebc4412f82e561173039fd85a089d65bcab",
        cohort: "research/current/epoch_bound_summary_zoom/COHORT.json",
        blob: "15d7b2b5ab6ede5ae06415ecedb660f1f2c33568",
        sha256: "618f533eb32d88f833575793864723fd52e1ef39417055d5705fb99ca0cdb3d2",
        length_bytes: 9803,
    },
    Input {
        commit: "75fdebde0081e1ff8f084bfa48d62416a889bd3b",
        tree: "9be8f7ff526f6ff3bf457023dd87c777f6bbc57b",
        cohort: "research/current/epoch_bound_summary_zoom_prospective/COHORT.json",
        blob: "b485cd6ef8367ded1c92b3084255113ca8da40d4",
        sha256: "a19960d88eeaa1788bd397ea0ad57df3be3b39c18411bd832fafcc13d32d2799",
        length_bytes: 10966,
    },
    Input {
        commit: "4cc3af409156527eba1c4cca487473792f0a536a",
        tree: "80a84dbf03d80b3ed27446dd2b1762aa178b5edc",
        cohort: "research/current/epoch_bound_summary_zoom_prospective_b/COHORT.json",
        blob: "125ab0d6902397e0fcd3a4b34fe29fd9ac7088f3",
        sha256: "941860a46b5a67038f9a2b7cda68cf869b268b61b7db7441209037a71bb45ef1",
        length_bytes: 11201,
    },
    Input {
        commit: "efe3c568c9358b0cf5192d35480a71bd6f26751f",
        tree: "0b04a3a1ccede720e252f5d3b7d0b8c49f1febec",
        cohort: "research/current/epoch_bound_summary_zoom_prospective_c/COHORT.json",
        blob: "630bad1a7ffb494dd2875ff0a872e6ffcd649137",
        sha256: "6c7581f7e66e1514c09e849b858409f41bdac9be726701cf343ecb7b971e2520",
        length_bytes: 13549,
    },
];
