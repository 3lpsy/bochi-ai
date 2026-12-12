/// Where a resolved request may be charged.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Billing {
    /// Plan traffic only: nothing is reserved.
    Free,
    /// A plan account serves it and a metered fallback may take over. Nothing is held until
    /// the fallback is chosen; the retry raises the hold to the estimate first.
    Fallback,
    /// A metered destination serves it: the estimate is held before dispatch.
    Metered,
}
impl Billing {
    /// The amount held before dispatch, given the request's full metered estimate.
    pub(crate) fn upfront(&self, estimate: i64) -> i64 {
        match self {
            Self::Metered => estimate,
            Self::Free | Self::Fallback => 0,
        }
    }
}

/// The configured price is zero while a metered destination would serve the request.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MissingPrice;

/// Decides billing for a resolved destination. An unpriced model never reaches a pool's metered
/// fallback, so its plan accounts still serve it; only a metered destination needs prices.
pub(crate) fn billing(
    metered: bool,
    fallback: &mut Option<String>,
    priced: bool,
    allow_hosted: bool,
) -> Result<Billing, MissingPrice> {
    if !priced {
        *fallback = None;
    }
    if !metered && !(allow_hosted && fallback.is_some()) {
        return Ok(Billing::Free);
    }
    match (priced, metered) {
        (false, _) => Err(MissingPrice),
        (true, true) => Ok(Billing::Metered),
        (true, false) => Ok(Billing::Fallback),
    }
}

#[cfg(test)]
mod tests;
