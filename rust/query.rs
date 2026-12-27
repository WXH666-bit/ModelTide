use crate::{
    parser::{iso, Counts},
    store::Store,
};
use anyhow::{ensure, Result};
use chrono::{
    DateTime, Duration, LocalResult, NaiveDate, NaiveTime, Offset, TimeZone, Timelike, Utc,
};
use chrono_tz::{GapInfo, Tz};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, Serialize, PartialEq, Eq, Hash)]
pub struct Query {
    pub range: String,
    pub timezone: String,
    pub start: String,
    pub end: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip)]
    pub zone: Tz,
    #[serde(skip)]
    first: NaiveDate,
    #[serde(skip)]
    last: NaiveDate,
}
pub fn zone(s: &str) -> Result<Tz> {
    s.parse()
        .ok()
        .or_else(|| {
            chrono_tz::TZ_VARIANTS
                .iter()
                .find(|z| z.name().eq_ignore_ascii_case(s))
                .copied()
        })
        .ok_or_else(|| anyhow::anyhow!("invalidTimezone"))
}
fn date(s: &Value) -> Result<NaiveDate> {
    let s = s.as_str().unwrap_or_default();
    let day = s
        .parse::<NaiveDate>()
        .map_err(|_| anyhow::anyhow!("invalidDates"))?;
    ensure!(day.to_string() == s && s.len() == 10, "invalidDates");
    Ok(day)
}
impl Query {
    pub fn new(v: &Value, now: DateTime<Utc>, default_tz: &str) -> Result<Self> {
        let range = v
            .get("range")
            .map(|v| v.as_str().unwrap_or(""))
            .unwrap_or("today");
        let timezone = v
            .get("timezone")
            .map(|v| v.as_str().unwrap_or(""))
            .unwrap_or(default_tz);
        let zone = zone(timezone)?;
        let today = now.with_timezone(&zone).date_naive();
        let (first, last) = match range {
            "today" => (today, today),
            "7d" => (today - Duration::days(6), today),
            "30d" => (today - Duration::days(29), today),
            "month" => (chrono::Datelike::with_day(&today, 1).unwrap(), today),
            "custom" => (date(&v["start"])?, date(&v["end"])?),
            _ => anyhow::bail!("invalidRange"),
        };
        ensure!(first <= last, "invalidDates");
        ensure!((last - first).num_days() <= 366, "rangeTooLong");
        Ok(Self {
            range: range.into(),
            timezone: timezone.into(),
            start: first.to_string(),
            end: last.to_string(),
            model: v["model"]
                .as_str()
                .filter(|m| !m.is_empty())
                .map(str::to_owned),
            zone,
            first,
            last,
        })
    }
    pub fn placeholder(&self) -> Value {
        json!({"query":self,"summary":null,"models":[],"availableModels":[],"buckets":[],"updatedAt":null,
    "coverage":{"first":null,"last":null,"state":"indexing","issues":0,"files":0,"processedFiles":0}})
    }

    fn day_count(&self) -> usize {
        (self.last - self.first).num_days() as usize + 1
    }

    // N calendar days share N+1 UTC cutoffs. A skipped date has an empty interval.
    fn day_boundaries(&self) -> Option<Vec<String>> {
        self.first
            .iter_days()
            .take(self.day_count() + 1)
            .map(|day| {
                let midnight = day.and_time(NaiveTime::MIN);
                let start = match self.zone.from_local_datetime(&midnight) {
                    LocalResult::Single(t) => t,
                    LocalResult::None => GapInfo::new(&midnight, &self.zone)?.end?,
                    // Normally both occurrences of midnight belong to one continuous day.
                    LocalResult::Ambiguous(first, second)
                        if (second - Duration::seconds(1)).date_naive() == day =>
                    {
                        first
                    }
                    // Some historical rollbacks briefly return to yesterday (Goose Bay).
                    LocalResult::Ambiguous(_, _) => return None,
                };
                Some(iso(start.to_utc()))
            })
            .collect()
    }
}
#[derive(Default)]
struct Total {
    counts: Counts,
    sessions: HashSet<String>,
}
impl Total {
    fn add(&mut self, c: Counts, s: &str) {
        self.counts.input += c.input;
        self.counts.output += c.output;
        self.counts.cached += c.cached;
        self.counts.reasoning += c.reasoning;
        if !self.sessions.contains(s) {
            self.sessions.insert(s.to_owned());
        }
    }
    fn as_value(&self) -> Value {
        let c = self.counts;
        json!({"input":c.input,"output":c.output,"cached":c.cached,"reasoning":c.reasoning,"total":c.total(),"sessions":self.sessions.len()})
    }
}
fn hour_key(local: DateTime<Tz>) -> (u32, i32) {
    (local.hour(), local.offset().fix().local_minus_utc())
}
fn offset_name(seconds: i32) -> String {
    if seconds == 0 {
        return "GMT".to_string();
    }
    let sign = if seconds < 0 { '-' } else { '+' };
    let mins = seconds.abs() / 60;
    let mut s = format!("GMT{sign}{}", mins / 60);
    if mins % 60 != 0 {
        s.push_str(&format!(":{:02}", mins % 60))
    }
    s
}
impl Store {
    pub fn query(&self, q: &Query) -> Result<Value> {
        let hourly = q.range == "today";
        let boundaries = if hourly { None } else { q.day_boundaries() };
        let min = q.first.and_time(NaiveTime::MIN).and_utc() - Duration::hours(14);
        let max = q.last.and_time(NaiveTime::MIN).and_utc() + Duration::hours(38);
        let mut stmt = self.db.prepare_cached(
            "SELECT timestamp,session,model,input,output,cached,reasoning FROM events
             WHERE timestamp>=? AND timestamp<? ORDER BY timestamp",
        )?;
        let mut rows = match &boundaries {
            Some(cuts) => stmt.query([&cuts[0], &cuts[cuts.len() - 1]])?,
            None => stmt.query([iso(min), iso(max)])?,
        };
        let mut totals = Total::default();
        let mut models = BTreeMap::<String, Total>::new();
        let mut days = vec![None; q.day_count()];
        let mut day_index = 0;
        let mut hours = HashMap::<(u32, i32), i64>::new();
        while let Some(row) = rows.next()? {
            let stamp = row.get_ref(0)?.as_str()?;
            let hour = if let Some(cuts) = &boundaries {
                // Both index formats store fixed-width UTC milliseconds. The SQL upper
                // bound excludes the last cutoff, even when several dates are empty.
                while stamp >= cuts[day_index + 1].as_str() {
                    day_index += 1;
                }
                None
            } else {
                let local = stamp.parse::<DateTime<Utc>>()?.with_timezone(&q.zone);
                let day = local.date_naive();
                if day < q.first || day > q.last {
                    continue;
                }
                day_index = (day - q.first).num_days() as usize;
                hourly.then(|| hour_key(local))
            };
            let model = row.get_ref(2)?.as_str()?;
            if !models.contains_key(model) {
                models.insert(model.into(), Total::default());
            }
            if q.model.as_ref().is_some_and(|name| name != model) {
                continue;
            }
            let session = row.get_ref(1)?.as_str()?;
            let c = Counts {
                input: row.get(3)?,
                output: row.get(4)?,
                cached: row.get(5)?,
                reasoning: row.get(6)?,
            };
            totals.add(c, session);
            models.get_mut(model).unwrap().add(c, session);
            if let Some(hour) = hour {
                *hours.entry(hour).or_default() += c.total()
            } else {
                *days[day_index].get_or_insert(0) += c.total()
            }
        }
        let mut buckets = vec![];
        if hourly {
            let mut seen = HashSet::new();
            let mut stamp = min;
            while stamp < max {
                let local = stamp.with_timezone(&q.zone);
                stamp += Duration::minutes(15);
                let key = hour_key(local);
                if local.date_naive() != q.first || !seen.insert(key) {
                    continue;
                }
                let suffix = offset_name(key.1);
                buckets.push(json!({"key":format!("{}T{:02} {}",q.start,key.0,suffix),"label":format!("{:02}:{:02} {}",key.0,local.minute(),suffix),"total":hours.get(&key)}));
            }
        } else {
            for (day, total) in q.first.iter_days().zip(days) {
                buckets.push(json!({"key":day.to_string(),"label":day.format("%m/%d").to_string(),"total":total}));
            }
        }
        let available = models.keys().collect::<Vec<_>>();
        let mut breakdown = Vec::new();
        for (name, m) in &models {
            if m.sessions.is_empty() {
                continue;
            }
            let mut item = m.as_value();
            item["model"] = json!(name);
            item["share"] = json!(if totals.counts.total() == 0 {
                0.
            } else {
                m.counts.total() as f64 / totals.counts.total() as f64
            });
            breakdown.push(item);
        }
        breakdown.sort_by_key(|m| std::cmp::Reverse(m["total"].as_i64()));
        let c = &self.coverage;
        let empty = totals.sessions.is_empty();
        Ok(
            json!({"query":q,"summary":if empty{Value::Null}else{totals.as_value()},"models":breakdown,"availableModels":available,"buckets":buckets,
    "coverage":{"first":c.first,"last":c.last,"state":if c.issues>0{"partial"}else if empty{"empty"}else{"available"},"issues":c.issues,"files":c.files,"processedFiles":c.files}}),
        )
    }
}

#[cfg(test)]
#[path = "../tests/unit/query.rs"]
mod tests;
