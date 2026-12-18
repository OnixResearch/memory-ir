use super::*;

pub struct HierarchyRequest<'a> {
    pub case: &'a super::super::cases::Case,
    pub config: &'a super::super::host::Config,
    pub seed: u64,
    pub source_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
}

struct Builder<'a> {
    host: &'a mut super::super::host::Repository,
    meter: &'a mut super::super::meter::CallLedger,
    case: &'a super::super::cases::Case,
    config: &'a super::super::host::Config,
    seed: u64,
    source: super::super::super::SourceSelection,
    page_plan: neural_stream_memory_ir_query_core::query::Plan,
    page: neural_stream_memory_ir_query_core::query::Page,
    eligible: Vec<&'a super::super::cases::Source>,
    current: Vec<Node>,
    index: usize,
}

/// Generate the exact balanced pair hierarchy with actual repository admission.
/// Zero leaves are coarse unavailable; one raw leaf is promoted with no call.
pub fn construct(
    host: &mut super::super::host::Repository,
    meter: &mut super::super::meter::CallLedger,
    request: HierarchyRequest<'_>,
) -> Result<Option<Built>, &'static str> {
    let eligible = request.case.eligible();
    if eligible.is_empty() {
        return Ok(None);
    }
    let plan = fixed_plan(eligible.len())?;
    let mut builder = Builder::new(host, meter, request, eligible)?;
    for level in &plan.levels {
        builder.run_level(level)?;
    }
    if builder.index != builder.eligible.len().saturating_sub(1) || builder.current.len() != 1 {
        return Err("unobserved or extra summary merge");
    }
    Ok(Some(Built {
        root: builder.current.remove(0),
        original: builder.source,
        plan,
    }))
}

fn fixed_plan(
    eligible_count: usize,
) -> Result<neural_stream_memory_ir_core::summary_zoom::evaluation::Plan, &'static str> {
    let count = u8::try_from(eligible_count).map_err(|_| "source count")?;
    neural_stream_memory_ir_core::summary_zoom::evaluation::plan(count)
        .map_err(|_| "hierarchy plan unavailable")
}

fn raw_nodes(count: usize) -> Vec<Node> {
    let mut current = Vec::with_capacity(count);
    for index in 0..count {
        current.push(Node {
            first: index,
            last: index,
            kind: Kind::Raw(index),
        });
    }
    current
}

impl<'a> Builder<'a> {
    fn new(
        host: &'a mut super::super::host::Repository,
        meter: &'a mut super::super::meter::CallLedger,
        request: HierarchyRequest<'a>,
        eligible: Vec<&'a super::super::cases::Source>,
    ) -> Result<Self, &'static str> {
        let (source, page_plan, page) =
            source_page(host, request.case, request.config, request.source_epoch)?;
        let current = raw_nodes(eligible.len());
        Ok(Self {
            host,
            meter,
            case: request.case,
            config: request.config,
            seed: request.seed,
            source,
            page_plan,
            page,
            eligible,
            current,
            index: 0,
        })
    }

    fn run_level(
        &mut self,
        level: &[neural_stream_memory_ir_core::summary_zoom::evaluation::Merge],
    ) -> Result<(), &'static str> {
        let mut owned: Vec<Option<Node>> = std::mem::take(&mut self.current)
            .into_iter()
            .map(Some)
            .collect();
        let mut next = Vec::with_capacity(owned.len().div_ceil(2));
        for pair in level {
            let (left, right) = take_pair(&mut owned, pair)?;
            next.push(self.merge_pair(left, right)?);
        }
        next.extend(owned.into_iter().flatten());
        next.sort_by_key(|node| node.first);
        self.current = next;
        Ok(())
    }

    fn merge_pair(&mut self, left: Node, right: Node) -> Result<Node, &'static str> {
        let merged = combine(
            self.host,
            self.meter,
            PairInput {
                case: self.case,
                config: self.config,
                source: &self.source,
                page_plan: &self.page_plan,
                page: &self.page,
                eligible: &self.eligible,
                seed: self.seed,
                index: self.index,
                left,
                right,
            },
        )?;
        self.index = self.index.checked_add(1).ok_or("merge index overflow")?;
        Ok(merged)
    }
}

fn take_pair(
    owned: &mut [Option<Node>],
    pair: &neural_stream_memory_ir_core::summary_zoom::evaluation::Merge,
) -> Result<(Node, Node), &'static str> {
    let left = owned
        .get_mut(usize::from(pair.left))
        .and_then(Option::take)
        .ok_or("left tree child missing")?;
    let right = owned
        .get_mut(usize::from(pair.right))
        .and_then(Option::take)
        .ok_or("right tree child missing")?;
    if (left.first, right.last) != (usize::from(pair.first_leaf), usize::from(pair.last_leaf)) {
        return Err("fixed hierarchy changed");
    }
    Ok((left, right))
}
