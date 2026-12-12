use crate::{
    count,
    fields::{field, request_time, sum},
};
use bochi_ai_orm::record;
use bochi_ai_wire_usage::{RecentRequestData, TrafficBucketData, TrafficOverviewData};
use chrono::{DateTime, Duration, Utc};
use sea_orm::{
    ColumnTrait, DatabaseConnection, DbErr, EntityTrait, ExprTrait, FromQueryResult, QueryFilter,
    QueryOrder, QuerySelect, TransactionTrait,
    sea_query::{Expr, Func},
};

#[derive(FromQueryResult)]
struct Bin {
    slot: i64,
    requests: i64,
    successful: i64,
    input_tokens: i64,
    output_tokens: i64,
    spend_micros: i64,
}
/// Round bucket widths: the narrowest that draws the window in at most this many bars.
const WIDTHS: [u32; 3] = [5, 15, 60];
const MAX_BARS: u32 = 24;

/// The bucket width in minutes, the first bucket's start and the bucket count for a window ending
/// now. Buckets align to the clock, so the first may start before the window and the last is the
/// current, partial one.
fn buckets(now_ms: i64, minutes: u32) -> (u32, i64, u32) {
    let width = WIDTHS
        .into_iter()
        .find(|w| minutes.div_ceil(*w) <= MAX_BARS)
        .unwrap_or(60);
    let span = i64::from(width) * 60_000;
    let start = (now_ms - i64::from(minutes) * 60_000).div_euclid(span) * span;
    let bins = (now_ms.div_euclid(span) * span - start) / span + 1;
    (width, start, bins as u32)
}

pub async fn overview(
    db: &DatabaseConnection,
    now: DateTime<Utc>,
    minutes: u32,
) -> Result<TrafficOverviewData, DbErr> {
    if !(1..=1440).contains(&minutes) {
        return Err(DbErr::Custom(
            "traffic window outside 1 through 1440 minutes".into(),
        ));
    }
    let (width, since_ms, bins) = buckets(now.timestamp_millis(), minutes);
    let since = DateTime::from_timestamp_millis(since_ms)
        .ok_or_else(|| DbErr::Custom("invalid traffic window start".into()))?;
    // SQLite parses RFC 3339 timestamps including offsets. Milliseconds keep bucket arithmetic integral.
    let day = request_time();
    let at = Expr::from(Func::cust("round").arg(day.clone().sub(2_440_587.5).mul(86_400_000)))
        .cast_as("INTEGER");
    let slot = at.sub(since_ms).div(i64::from(width) * 60_000);
    let success: Expr = Expr::case(field("$.outcome").eq("Succeeded"), 1)
        .finally(0)
        .into();
    let tx = db.begin().await?;
    let rows = record::Entity::find()
        .select_only()
        .column_as(slot.clone(), "slot")
        .column_as(record::Column::Id.count(), "requests")
        .column_as(success.sum(), "successful")
        .column_as(sum("$.input_tokens"), "input_tokens")
        .column_as(sum("$.output_tokens"), "output_tokens")
        .column_as(sum("$.spend_micros"), "spend_micros")
        .filter(record::Column::Kind.eq("requests"))
        .filter(day.between(
            Func::cust("julianday").arg(since.to_rfc3339()),
            Func::cust("julianday").arg(now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)),
        ))
        .group_by(slot)
        .into_model::<Bin>()
        .all(&tx)
        .await?;
    let recent_requests = record::Entity::find()
        .select_only()
        .column(record::Column::Id)
        .column_as(field("$.model"), "model")
        .column_as(field("$.key"), "key_id")
        .column_as(field("$.outcome"), "outcome")
        .filter(record::Column::Kind.eq("requests"))
        .filter(request_time().lte(Func::cust("julianday").arg(now.to_rfc3339())))
        .order_by_desc(request_time())
        .order_by_desc(record::Column::Id)
        .limit(8)
        .into_tuple::<(String, Option<String>, Option<String>, Option<String>)>()
        .all(&tx)
        .await?
        .into_iter()
        .map(|(request_id, model, key_id, outcome)| RecentRequestData {
            request_id,
            model,
            key_id,
            outcome,
        })
        .collect();
    let accounts = count(&tx, "subscriptions").await?;
    tx.commit().await?;
    let history = (0..bins)
        .map(|i| TrafficBucketData {
            start: since + Duration::minutes(i64::from(i * width)),
            requests: 0,
            successful: 0,
        })
        .collect();
    let mut overview = TrafficOverviewData {
        requests: 0,
        successful: 0,
        input_tokens: 0,
        output_tokens: 0,
        spend_micros: 0,
        accounts,
        bucket_minutes: width,
        recent_requests,
        history,
    };
    for row in rows {
        let bucket = &mut overview.history[(row.slot as usize).min(bins as usize - 1)];
        bucket.requests += row.requests;
        bucket.successful += row.successful;
        overview.requests += row.requests;
        overview.successful += row.successful;
        overview.input_tokens = overview.input_tokens.saturating_add(row.input_tokens);
        overview.output_tokens = overview.output_tokens.saturating_add(row.output_tokens);
        overview.spend_micros = overview.spend_micros.saturating_add(row.spend_micros);
    }
    Ok(overview)
}

#[cfg(test)]
mod tests {
    use super::buckets;
    use chrono::{TimeZone, Utc};

    #[test]
    fn buckets_are_round_and_aligned_to_the_clock() {
        let at = |h, m| {
            Utc.with_ymd_and_hms(2026, 8, 4, h, m, 0)
                .unwrap()
                .timestamp_millis()
        };
        let now = at(10, 7);
        assert_eq!(buckets(now, 60), (5, at(9, 5), 13));
        assert_eq!(buckets(now, 360), (15, at(4, 0), 25));
        let (width, start, bins) = buckets(now, 1440);
        assert_eq!((width, bins), (60, 25));
        assert_eq!(start, at(10, 0) - 24 * 3_600_000);
        assert_eq!(buckets(at(10, 0), 60), (5, at(9, 0), 13));
    }
}
