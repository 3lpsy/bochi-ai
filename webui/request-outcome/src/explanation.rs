/// Why a request ended with `outcome`, for the outcomes that need a reason.
pub fn explanation(outcome: &str) -> Option<&'static str> {
    Some(match outcome {
        "Model denied" => {
            "The requested model is outside this key’s grants or belongs to another team."
        }
        "Resource access denied" => {
            "This operation requires a provider project reserved for the requesting team."
        }
        "Provider scope denied" => "The provider project is reserved for a different team.",
        "Input denied" => "The team’s input guard rejected a credential-bearing request.",
        "Rate limited" => "The request exceeded the team’s request, token or concurrency limit.",
        "Reservation denied" => {
            "The gateway could not reserve the estimated cost within the key and team budgets."
        }
        "Missing price" => "The metered destination has no configured price.",
        "Fallback denied" => "The team policy disallows the pool’s metered fallback.",
        "Operator provider denied" => {
            "The selected provider is reserved for organization administration."
        }
        "Upstream connection failed" => "The upstream connection failed before a response arrived.",
        "Upstream error" => "The selected upstream returned an unsuccessful HTTP response.",
        "Stream interrupted" => "The response stream ended before the upstream completion event.",
        "Response storage failed" => "The gateway could not persist the response history.",
        "Interrupted" => "The request ended before a final response was recorded.",
        _ => return None,
    })
}
