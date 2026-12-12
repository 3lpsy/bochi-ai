# bochi-ai-subscription-balancing

`choose(pool, candidates, model, now, turn, pinned)` selects the next subscription account for one model request. The subscription service supplies a validated [pool](../wire-pools), `Candidate` readings, Unix time in seconds, a weighted rotation cursor and an optional pinned account. A `Choice` carries the account ID and the decisions for the operator log.

For example, under `earliest_reset` an account that resets in two minutes wins over one that resets tomorrow if both clear the reserve. An exhausted weekly window excludes the first account even when its five-hour window and session pin would otherwise favor it. `most_remaining` compares the lowest applicable percentage. Weighted round-robin uses the supplied cursor. Priority follows member order.

Eligibility runs before affinity and strategy. A stale account permitted as a last resort can win only when no fresh candidate qualifies. The function performs no I/O. The caller owns cursor updates, credential binding, retry and the explicit metered fallback when `Choice::account` is empty. The routing preview calls the same function without advancing the cursor.
