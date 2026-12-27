use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

// Field order is part of the v0.1.9 JSON.stringify event key.
#[derive(Debug, Copy, Clone, Default, Serialize, Deserialize)]
pub struct Counts {
    pub input: i64,
    pub output: i64,
    pub cached: i64,
    pub reasoning: i64,
}
impl Counts {
    fn parse(v: &Value) -> Option<Self> {
        fn number(v: &Value) -> Option<i64> {
            let n = v.as_f64()?;
            (n.fract() == 0. && (0.0..=9_007_199_254_740_991.0).contains(&n)).then_some(n as i64)
        }
        Some(Self {
            input: number(&v["input_tokens"])?,
            output: number(&v["output_tokens"])?,
            cached: number(&v["cached_input_tokens"]).unwrap_or(0),
            reasoning: number(&v["reasoning_output_tokens"]).unwrap_or(0),
        })
    }
    pub fn total(&self) -> i64 {
        self.input + self.output
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct State {
    session: String,
    model: String,
    #[serde(default)]
    created: String,
    parent: Option<String>,
    previous: Option<Counts>,
    boundary: Option<String>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            session: String::new(),
            model: "unknown".into(),
            created: String::new(),
            parent: None,
            previous: None,
            boundary: None,
        }
    }
}
pub fn iso(ts: DateTime<Utc>) -> String {
    ts.to_rfc3339_opts(SecondsFormat::Millis, true)
}
fn instant(s: &str) -> Option<String> {
    Some(iso(s.parse::<DateTime<Utc>>().ok()?))
}
pub struct Event<'a> {
    pub key: String,
    pub session: &'a str,
    pub timestamp: String,
    pub model: &'a str,
    pub delta: Counts,
    pub uncertain: bool,
}
impl State {
    pub fn parse(&mut self, record: &Value) -> Result<Option<Event<'_>>, &'static str> {
        let payload = &record["payload"];
        if !payload.is_object() {
            return Ok(None);
        }
        let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
        match record["type"].as_str() {
            Some("session_meta") => {
                self.session = text(&payload["id"]).ok_or("missing_session_id")?;
                self.created = text(&payload["timestamp"])
                    .or_else(|| text(&record["timestamp"]))
                    .unwrap_or_default();
                self.parent = text(&payload["forked_from_id"])
                    .or_else(|| text(&payload["forked_from_thread_id"]));
                return Ok(None);
            }
            Some("turn_context") => {
                if let Some(name) = text(&payload["model"]) {
                    self.model = name
                }
                return Ok(None);
            }
            Some("event_msg") if payload["type"] == "token_count" && !payload["info"].is_null() => {
            }
            _ => return Ok(None),
        }
        let info = &payload["info"];
        let cum = Counts::parse(&info["total_token_usage"]).ok_or("invalid_usage")?;
        let last = Counts::parse(&info["last_token_usage"]);
        let timestamp = record["timestamp"]
            .as_str()
            .and_then(instant)
            .ok_or("invalid_usage")?;
        if self.session.is_empty() {
            return Err("invalid_usage");
        }
        let inherited = self.parent.is_some()
            && !self.created.is_empty()
            && timestamp < instant(&self.created).ok_or("invalid_json_or_usage")?;
        let mut uncertain =
            self.model == "unknown" || (self.previous.is_none() && self.parent.is_some());
        let mut delta = match self.previous {
            Some(p) if p.input == cum.input && p.output == cum.output => return Ok(None),
            Some(p) if p.input <= cum.input && p.output <= cum.output => Counts {
                input: cum.input - p.input,
                output: cum.output - p.output,
                cached: cum.cached - p.cached,
                reasoning: cum.reasoning - p.reasoning,
            },
            Some(_) => {
                uncertain = true;
                last.unwrap_or(cum)
            }
            None => match last {
                Some(l) if l.input != cum.input || l.output != cum.output => {
                    uncertain = true;
                    l
                }
                _ => cum,
            },
        };
        // A fork advances through the replayed prefix without billing it again.
        self.previous = Some(cum);
        if inherited || delta.total() == 0 {
            return Ok(None);
        }
        uncertain |= !(0..=delta.input).contains(&delta.cached)
            || !(0..=delta.output).contains(&delta.reasoning);
        delta.cached = delta.cached.clamp(0, delta.input);
        delta.reasoning = delta.reasoning.clamp(0, delta.output);
        let key = crate::hash(
            serde_json::to_vec(&(&self.session, &timestamp, cum, &self.boundary)).unwrap(),
        );
        Ok(Some(Event {
            key,
            session: &self.session,
            timestamp,
            model: &self.model,
            delta,
            uncertain,
        }))
    }
}
