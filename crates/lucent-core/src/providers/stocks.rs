//! Stock Watchlist: last price, the day's change and an intraday line per ticker, from Yahoo Finance's public chart
//! endpoint (no account, no key). The request carries nothing but the tickers.

use std::time::Duration;

use serde_json::{Map, Value, json};

/// The tickers a fresh widget watches.
pub const DEFAULT: [&str; 5] = ["AAPL", "MSFT", "NVDA", "TSLA", "AMZN"];

/// `AAPL, msft ;nvda` as `["AAPL","MSFT","NVDA"]` (letters, digits, `.`, `-`, `^`, `=`; at most 8).
pub fn parse(list: &str) -> Vec<String> {
    let v: Vec<String> = list
        .split([',', ';', ' '])
        .map(|t| t.trim().to_ascii_uppercase())
        .filter(|t| !t.is_empty() && t.len() <= 12 && t.chars().all(|c| c.is_ascii_alphanumeric() || ".-^=".contains(c)))
        .take(8)
        .collect();
    if v.is_empty() { DEFAULT.iter().map(|s| s.to_string()).collect() } else { v }
}

fn quote(v: &Value) -> Option<Value> {
    let r = v.pointer("/chart/result/0")?;
    let meta = &r["meta"];
    let price = meta.get("regularMarketPrice")?.as_f64()?;
    let prev = meta.get("chartPreviousClose").or_else(|| meta.get("previousClose")).and_then(Value::as_f64).unwrap_or(price);
    let change = if prev.abs() > f64::EPSILON { (price - prev) / prev * 100.0 } else { 0.0 };
    let line: Vec<f64> = r.pointer("/indicators/quote/0/close").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    Some(json!({ "price": price, "change": change, "currency": meta.get("currency").and_then(Value::as_str).unwrap_or("USD"), "line": line }))
}

/// `{ order: [..], quotes: { AAPL: { price, change, currency, line } } }`; a ticker that fails is left out.
pub async fn fetch(list: &str) -> Result<Value, String> {
    let tickers = parse(list);
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(12))
        .user_agent(concat!("Nyxbar/", env!("CARGO_PKG_VERSION"), " (Windows)"))
        .build()
        .map_err(|e| e.to_string())?;
    let mut quotes = Map::new();
    for t in &tickers {
        let url = format!("https://query1.finance.yahoo.com/v8/finance/chart/{t}");
        let Ok(res) = client.get(url).query(&[("range", "1d"), ("interval", "15m")]).send().await else { continue };
        let Ok(v) = res.json::<Value>().await else { continue };
        if let Some(q) = quote(&v) {
            quotes.insert(t.clone(), q);
        }
    }
    if quotes.is_empty() {
        return Err("no quotes".into());
    }
    Ok(json!({ "order": tickers, "quotes": quotes }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tickers_are_cleaned() {
        assert_eq!(parse("aapl, msft;  ^gspc bad/one"), vec!["AAPL", "MSFT", "^GSPC"]);
        assert_eq!(parse("  ").len(), DEFAULT.len());
    }

    #[test]
    fn a_chart_reads_as_a_quote() {
        let v = json!({"chart":{"result":[{"meta":{"regularMarketPrice":110.0,"chartPreviousClose":100.0,"currency":"USD"},"indicators":{"quote":[{"close":[100.0,null,110.0]}]}}]}});
        let q = quote(&v).unwrap();
        assert_eq!(q["change"], json!(10.0));
        assert_eq!(q["line"].as_array().unwrap().len(), 2);
    }
}
