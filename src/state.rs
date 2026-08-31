use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub balances: HashMap<String, i64>,
    pub names: HashMap<String, String>,
    pub transactions: HashMap<String, TxResult>,
    pub transaction_order: VecDeque<String>,
    pub audit: VecDeque<Audit>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TxResult {
    pub fingerprint: String,
    pub balances: HashMap<String, i64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Audit {
    pub timestamp: u64,
    pub actor: String,
    pub action: String,
    pub account_id: String,
    pub amount: i64,
    pub balance: i64,
    pub transaction_id: Option<String>,
}
