use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub economy: Economy,
    pub security: Security,
    pub messages: Messages,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Economy {
    pub currency_name: String,
    pub currency_name_plural: String,
    pub currency_symbol: String,
    pub starting_balance: i64,
    pub minimum_balance: i64,
    pub maximum_balance: i64,
    pub maximum_transaction: i64,
    pub allow_self_pay: bool,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Security {
    pub allowed_plugins: Vec<String>,
    pub allow_unlisted_balance_reads: bool,
    pub allow_unlisted_mutations: bool,
    pub require_transaction_id: bool,
    pub max_idempotency_records: usize,
    pub max_audit_records: usize,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Messages {
    pub balance: String,
    pub paid: String,
    pub received: String,
    pub admin_changed: String,
}
impl Default for Economy {
    fn default() -> Self {
        Self {
            currency_name: "coin".into(),
            currency_name_plural: "coins".into(),
            currency_symbol: "$".into(),
            starting_balance: 1000,
            minimum_balance: 0,
            maximum_balance: 9_000_000_000_000_000,
            maximum_transaction: 1_000_000_000,
            allow_self_pay: false,
        }
    }
}
impl Default for Security {
    fn default() -> Self {
        Self {
            allowed_plugins: vec!["CalabazaFactions".into()],
            allow_unlisted_balance_reads: true,
            allow_unlisted_mutations: false,
            require_transaction_id: true,
            max_idempotency_records: 10_000,
            max_audit_records: 10_000,
        }
    }
}
impl Default for Messages {
    fn default() -> Self {
        Self {
            balance: "Balance: {symbol}{balance}".into(),
            paid: "Paid {target} {symbol}{amount}.".into(),
            received: "Received {symbol}{amount} from {sender}.".into(),
            admin_changed: "Updated {target}'s balance to {symbol}{balance}.".into(),
        }
    }
}
impl Config {
    pub fn validate(&self) -> Result<(), String> {
        let e = &self.economy;
        if e.minimum_balance > e.starting_balance || e.starting_balance > e.maximum_balance {
            return Err("starting_balance must be within configured balance limits".into());
        }
        if e.maximum_transaction <= 0 || e.maximum_balance <= e.minimum_balance {
            return Err("economy limits are invalid".into());
        }
        Ok(())
    }
}
