/// Failure in pre-query planning, the observed query, or image admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// Pure query-to-image boundary refused supplied facts.
    Domain(neural_stream_memory_ir_core::summary_zoom::Error),
    /// Accepted query application operation failed.
    Query(crate::query::OperationFailure),
}

impl core::fmt::Display for Error {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "epoch-bound projection failure: {self:?}")
    }
}

impl std::error::Error for Error {}

/// Observed query receipt and pure ephemeral image plan; not a summary receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Response {
    /// Restricted audit plan, not safe to publish to an unprivileged principal.
    pub plan: neural_stream_memory_ir_core::summary_zoom::Plan,
    /// Receipt recorded by the accepted query operation after its scan.
    pub query_receipt: crate::query::Receipt,
}

/// Require an explicit epoch before invoking any application-owned query port.
pub fn execute<Host>(
    host: &mut Host,
    request: neural_stream_memory_ir_core::summary_zoom::Request,
) -> Result<Response, Error>
where
    Host: crate::query::RepositoryPort + crate::query::ReceiptPort,
{
    let prepared =
        neural_stream_memory_ir_core::summary_zoom::prepare(request).map_err(Error::Domain)?;
    let query = crate::query::flow::execute_plan(
        host,
        prepared.query_plan(),
        crate::query::Source::Authoritative,
    )
    .map_err(Error::Query)?;
    let plan = neural_stream_memory_ir_core::summary_zoom::complete(prepared, query.page)
        .map_err(Error::Domain)?;
    Ok(Response {
        plan,
        query_receipt: query.receipt,
    })
}
