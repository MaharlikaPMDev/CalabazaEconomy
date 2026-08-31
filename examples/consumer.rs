use pumpkin_plugin_api::ipc;
use serde_json::{Value, json};

fn main() {}

fn economy(request: Value) -> Result<Value, String> {
    let payload = serde_json::to_vec(&request).map_err(|error| error.to_string())?;
    let bytes = ipc::send_ipc_message("CalabazaEconomy", &payload)
        .map_err(|()| "CalabazaEconomy is unavailable".to_string())?
        .map_err(|error| format!("economy rejected request: {error}"))?;
    let response: Value = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    if response.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(response
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("operation failed")
            .into());
    }
    Ok(response)
}

pub fn balance(player_uuid: &str) -> Result<i64, String> {
    economy(json!({"schema":"calabazabank.ipc","version":1,"action":"balance","account_id":player_uuid}))?
        .get("balance").and_then(Value::as_i64).ok_or("missing balance".into())
}

pub fn debit(player_uuid: &str, amount: i64, transaction_id: &str) -> Result<(), String> {
    economy(
        json!({"schema":"calabazabank.ipc","version":1,"action":"debit","account_id":player_uuid,"amount":amount,"transaction_id":transaction_id,"reason":"example purchase"}),
    )?;
    Ok(())
}

pub fn credit(player_uuid: &str, amount: i64, transaction_id: &str) -> Result<(), String> {
    economy(
        json!({"schema":"calabazabank.ipc","version":1,"action":"credit","account_id":player_uuid,"amount":amount,"transaction_id":transaction_id,"reason":"example reward"}),
    )?;
    Ok(())
}
