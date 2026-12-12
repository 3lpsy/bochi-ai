# Usage accounting

Reserves the estimated charge against both virtual-key and team limits in the caller's SQLite write transaction. Each request ID can be reserved once. `raise_in` lifts an open hold to a larger estimate under the current limits, for a request that moves from plan traffic to a metered fallback. Settlement releases the hold and records the final charge against the original UTC calendar month. Retrying settlement with the same amount is safe. `spent_many` reads one month's spend for a page of keys in one query.

All balance arithmetic uses integer millionths of a US dollar. A zero settlement releases a failed dispatch.

The first settled charge to reach a linked budget's advisory threshold creates one alert for that key or team and month, naming the budget. Operators can preview the effect of another charge against settled usage and outstanding reservations.
