//! Coin prices for the Crypto widget: Binance's public market data (no account, no key). The request carries nothing but
//! the coins' names.

use std::time::Duration;

use serde_json::{Map, Value, json};

/// The coins the widget offers.
pub const COINS: [&str; 8] = ["BTC", "ETH", "SOL", "BNB", "TON", "XRP", "DOGE", "ADA"];

fn number(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|n| n.as_f64().or_else(|| n.as_str()?.parse().ok()))
}

/// `ticker/24hr` as `{ BTC: { price, change } }`.
fn tickers(v: &Value) -> Map<String, Value> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let coin = t.get("symbol")?.as_str()?.strip_suffix("USDT")?;
            Some((coin.to_string(), json!({ "price": number(t, "lastPrice")?, "change": number(t, "priceChangePercent").unwrap_or(0.0) })))
        })
        .collect()
}

/// Every coin's price and its change over 24 hours, and the day's line of `coin`.
pub async fn fetch(coin: &str) -> Result<Value, String> {
    let coin = COINS.into_iter().find(|c| *c == coin).unwrap_or(COINS[0]);
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(12))
        .user_agent(concat!("Nyxbar/", env!("CARGO_PKG_VERSION"), " (Windows)"))
        .build()
        .map_err(|e| e.to_string())?;
    let symbols = format!("[{}]", COINS.map(|c| format!("\"{c}USDT\"")).join(","));
    let get = |url: &'static str, query: Vec<(&'static str, String)>| {
        let client = client.clone();
        async move {
            let res = client.get(url).query(&query).send().await.map_err(|e| e.to_string())?;
            res.error_for_status().map_err(|e| e.to_string())?.json::<Value>().await.map_err(|e| e.to_string())
        }
    };
    const TICKER: &str = "https://api.binance.com/api/v3/ticker/24hr";
    // One coin taken off the exchange refuses the whole list: then only the one the tile shows.
    let prices = match get(TICKER, vec![("symbols", symbols)]).await {
        Ok(v) => v,
        Err(_) => get(TICKER, vec![("symbols", format!("[\"{coin}USDT\"]"))]).await?,
    };
    let coins = tickers(&prices);
    if coins.is_empty() {
        return Err("no prices".into());
    }
    // The line is an extra: the prices show without it.
    let candles = get("https://api.binance.com/api/v3/klines", vec![("symbol", format!("{coin}USDT")), ("interval", "1h".into()), ("limit", "24".into())]).await.unwrap_or_default();
    let line: Vec<f64> = candles.as_array().into_iter().flatten().filter_map(|c| c.get(4)?.as_str()?.parse().ok()).collect();
    Ok(json!({ "coins": coins, "coin": coin, "line": line }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_come_as_text_and_other_pairs_are_left_out() {
        let v = json!([{ "symbol": "BTCUSDT", "lastPrice": "101234.50", "priceChangePercent": "-1.25" }, { "symbol": "BTCEUR", "lastPrice": "1" }, { "symbol": "ETHUSDT" }]);
        let t = tickers(&v);
        assert_eq!(t.len(), 1);
        assert_eq!(t["BTC"], json!({ "price": 101234.5, "change": -1.25 }));
    }
}
