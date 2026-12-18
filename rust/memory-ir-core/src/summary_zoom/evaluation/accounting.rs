//! Uniform observed, non-discounted model-call accounting for every arm.

/// Actual calls and tokens, never estimated from character lengths or cache.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Budget {
    /// One summary or answer HTTP request; no retry allowance.
    pub calls: u8,
    /// All observed prompt tokens, including cached prompt tokens.
    pub prompt_tokens: u32,
    /// All observed generated tokens.
    pub output_tokens: u32,
    /// Cached tokens recorded separately, never subtracted from the budget.
    pub cached_prompt_tokens: u32,
}

/// Missing or over-budget observed accounting is invalid evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BudgetError {
    /// One call did not return complete observed accounting.
    MissingObservation,
    /// A call or arm exceeded its frozen cap, or the charged totals are ones
    /// that no sequence of accepted calls produces.
    Exceeded,
}

impl Default for Budget {
    fn default() -> Self {
        Self::new()
    }
}

impl Budget {
    /// Start with no observed calls or tokens.
    pub const fn new() -> Self {
        Self {
            calls: 0,
            prompt_tokens: 0,
            output_tokens: 0,
            cached_prompt_tokens: 0,
        }
    }

    /// Charge a completed actual call before its output can be scored.
    ///
    /// Totals that `new` and accepted charges cannot produce are refused as
    /// `Exceeded` before anything is charged.
    pub fn charge(
        self,
        prompt_tokens: Option<u32>,
        output_tokens: Option<u32>,
        cached_prompt_tokens: Option<u32>,
    ) -> Result<Self, BudgetError> {
        if !self.is_reachable() {
            return Err(BudgetError::Exceeded);
        }
        let prompt = prompt_tokens.ok_or(BudgetError::MissingObservation)?;
        let output = output_tokens.ok_or(BudgetError::MissingObservation)?;
        let cached = cached_prompt_tokens.ok_or(BudgetError::MissingObservation)?;
        if prompt > 4096 || cached > prompt {
            return Err(BudgetError::Exceeded);
        }
        let calls = self.calls.checked_add(1).ok_or(BudgetError::Exceeded)?;
        let prompt_tokens = self
            .prompt_tokens
            .checked_add(prompt)
            .ok_or(BudgetError::Exceeded)?;
        let output_tokens = self
            .output_tokens
            .checked_add(output)
            .ok_or(BudgetError::Exceeded)?;
        let cached_prompt_tokens = self
            .cached_prompt_tokens
            .checked_add(cached)
            .ok_or(BudgetError::Exceeded)?;
        if calls > 8 || prompt_tokens.saturating_add(output_tokens) > 8192 {
            return Err(BudgetError::Exceeded);
        }
        Ok(Self {
            calls,
            prompt_tokens,
            output_tokens,
            cached_prompt_tokens,
        })
    }

    /// Whether `new` and accepted charges can produce these totals: cached
    /// within prompt tokens, at most 4096 prompt tokens per call, and no
    /// output without a call. Totals over the call or token cap need no check
    /// here; they only grow, so `charge` refuses them after adding.
    fn is_reachable(self) -> bool {
        self.cached_prompt_tokens <= self.prompt_tokens
            && self.prompt_tokens <= 4096 * u32::from(self.calls)
            && (self.calls > 0 || self.output_tokens == 0)
    }
}
