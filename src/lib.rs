mod config;
mod state;
mod storage;

use config::Config;
use pumpkin_plugin_api::{
    Context, Plugin, PluginMetadata, Server,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
        StringType,
    },
    commands::CommandHandler,
    events::{EventData, EventHandler, EventPriority, PlayerJoinEvent},
    permission::{Permission, PermissionDefault, PermissionLevel},
    permissions,
    text::TextComponent,
};
use serde_json::{Value, json};
use state::{Audit, State, TxResult};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

const PERM_USE: &str = "CalabazaEconomy:command.use";
const PERM_PAY: &str = "CalabazaEconomy:command.pay";
const PERM_ADMIN: &str = "CalabazaEconomy:command.admin";

struct App {
    config: Config,
    state: Mutex<State>,
    data_dir: PathBuf,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn test_app(name: &str) -> App {
        let dir = std::env::temp_dir().join(format!(
            "calabaza-economy-{name}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        App {
            config: Config::default(),
            state: Mutex::new(State::default()),
            data_dir: dir,
        }
    }
    fn call(app: &App, request: Value) -> Result<Value, String> {
        process_ipc(
            app,
            "CalabazaFactions",
            &serde_json::to_vec(&request).unwrap(),
        )
    }

    #[test]
    fn mutation_retries_are_idempotent() {
        let app = test_app("idempotent");
        let request = json!({"schema":"calabazabank.ipc","version":1,"action":"debit","account_id":"a","amount":100,"transaction_id":"tx-1"});
        assert_eq!(call(&app, request.clone()).unwrap()["balance"], 900);
        assert_eq!(call(&app, request).unwrap()["balance"], 900);
        assert_eq!(app.state.lock().unwrap().balances["a"], 900);
        let _ = fs::remove_dir_all(&app.data_dir);
    }

    #[test]
    fn transaction_ids_cannot_be_repurposed() {
        let app = test_app("conflict");
        call(&app, json!({"schema":"calabazabank.ipc","version":1,"action":"credit","account_id":"a","amount":10,"transaction_id":"same"})).unwrap();
        let error = call(&app, json!({"schema":"calabazabank.ipc","version":1,"action":"credit","account_id":"a","amount":20,"transaction_id":"same"})).unwrap_err();
        assert!(error.contains("different request"));
        assert_eq!(app.state.lock().unwrap().balances["a"], 1010);
        let _ = fs::remove_dir_all(&app.data_dir);
    }

    #[test]
    fn failed_transfer_rolls_back_source_account() {
        let mut app = test_app("rollback");
        app.config.economy.maximum_balance = 1050;
        let error = call(&app, json!({"schema":"calabazabank.ipc","version":1,"action":"transfer","account_id":"a","destination_account_id":"b","amount":100,"transaction_id":"tx"})).unwrap_err();
        assert!(error.contains("destination balance"));
        let state = app.state.lock().unwrap();
        assert_eq!(state.balances.get("a"), None);
        assert_eq!(state.balances.get("b"), None);
        drop(state);
        let _ = fs::remove_dir_all(&app.data_dir);
    }
}
impl App {
    fn load(data_dir: PathBuf) -> Result<Self, String> {
        let (config, state) = storage::load(&data_dir)?;
        Ok(Self {
            config,
            state: Mutex::new(state),
            data_dir,
        })
    }
    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
    fn id(p: &pumpkin_plugin_api::Player) -> String {
        p.get_id().to_string()
    }
    fn remember(&self, p: &pumpkin_plugin_api::Player) -> Result<(), String> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = Self::id(p);
        s.names.insert(id.clone(), p.get_name());
        s.balances
            .entry(id)
            .or_insert(self.config.economy.starting_balance);
        storage::save(&self.data_dir, &s)
    }
    fn balance_of(&self, s: &mut State, id: &str) -> i64 {
        *s.balances
            .entry(id.into())
            .or_insert(self.config.economy.starting_balance)
    }
    fn mutate<T>(&self, f: impl FnOnce(&mut State) -> Result<T, String>) -> Result<T, String> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let before = s.clone();
        match f(&mut s) {
            Ok(v) => {
                if let Err(e) = storage::save(&self.data_dir, &s) {
                    *s = before;
                    Err(format!("could not save economy state: {e}"))
                } else {
                    Ok(v)
                }
            }
            Err(e) => {
                *s = before;
                Err(e)
            }
        }
    }
    fn resolve(&self, server: &Server, name: &str) -> Option<(String, String)> {
        server
            .get_player_by_name(name)
            .map(|p| (Self::id(&p), p.get_name()))
            .or_else(|| {
                let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
                s.names
                    .iter()
                    .find(|(_, n)| n.eq_ignore_ascii_case(name))
                    .map(|(id, n)| (id.clone(), n.clone()))
            })
    }
    fn check_amount(&self, amount: i64) -> Result<(), String> {
        if amount <= 0 {
            return Err("amount must be positive".into());
        }
        if amount > self.config.economy.maximum_transaction {
            return Err("amount exceeds maximum_transaction".into());
        }
        Ok(())
    }
    fn trim(&self, s: &mut State) {
        while s.audit.len() > self.config.security.max_audit_records {
            s.audit.pop_front();
        }
        while s.transaction_order.len() > self.config.security.max_idempotency_records {
            if let Some(id) = s.transaction_order.pop_front() {
                s.transactions.remove(&id);
            }
        }
    }
}

struct CalabazaEconomy {
    app: Option<Arc<App>>,
}
impl Plugin for CalabazaEconomy {
    fn new() -> Self {
        Self { app: None }
    }
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "CalabazaEconomy".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["MaharlikaPMDev".into()],
            description: "Secure economy and IPC provider for PumpkinMC".into(),
            dependencies: vec![],
            permissions: vec![
                permissions::FS_READ_DATA.into(),
                permissions::FS_WRITE_DATA.into(),
            ],
        }
    }
    fn on_load(&mut self, context: Context) -> pumpkin_plugin_api::Result<()> {
        let app = Arc::new(App::load(PathBuf::from(context.get_data_folder()))?);
        for permission in [
            Permission {
                node: PERM_USE.into(),
                description: "View economy balance".into(),
                default: PermissionDefault::Allow,
                children: vec![],
            },
            Permission {
                node: PERM_PAY.into(),
                description: "Pay other players".into(),
                default: PermissionDefault::Allow,
                children: vec![],
            },
            Permission {
                node: PERM_ADMIN.into(),
                description: "Administer player balances".into(),
                default: PermissionDefault::Op(PermissionLevel::Three),
                children: vec![],
            },
        ] {
            context.register_permission(&permission)?;
        }
        register(
            &context,
            app.clone(),
            Op::Balance,
            &["balance", "bal"],
            PERM_USE,
        );
        register(&context, app.clone(), Op::Pay, &["pay"], PERM_PAY);
        register(&context, app.clone(), Op::Add, &["addmoney"], PERM_ADMIN);
        register(&context, app.clone(), Op::Set, &["setmoney"], PERM_ADMIN);
        register(&context, app.clone(), Op::Take, &["takemoney"], PERM_ADMIN);
        context.register_event_handler(Join(app.clone()), EventPriority::Normal, true)?;
        self.app = Some(app);
        tracing::info!("CalabazaEconomy v{} loaded", env!("CARGO_PKG_VERSION"));
        Ok(())
    }
    fn handle_ipc_message(&mut self, sender: String, message: Vec<u8>) -> Result<Vec<u8>, String> {
        let app = self.app.as_ref().ok_or("plugin is not loaded")?;
        let response = match process_ipc(app, &sender, &message) {
            Ok(v) => v,
            Err(e) => json!({"schema":"calabazabank.ipc","version":1,"ok":false,"error":e}),
        };
        serde_json::to_vec(&response).map_err(|e| e.to_string())
    }
}
pumpkin_plugin_api::register_plugin!(CalabazaEconomy);

struct Join(Arc<App>);
impl EventHandler<PlayerJoinEvent> for Join {
    fn handle(&self, _: Server, event: EventData<PlayerJoinEvent>) -> EventData<PlayerJoinEvent> {
        if let Err(e) = self.0.remember(&event.player) {
            tracing::error!("Could not save joined player: {e}");
        }
        event
    }
}
#[derive(Clone, Copy)]
enum Op {
    Balance,
    Pay,
    Add,
    Set,
    Take,
}
struct Handler {
    app: Arc<App>,
    op: Op,
}
fn register(context: &Context, app: Arc<App>, op: Op, names: &[&str], permission: &str) {
    let aliases = names.iter().map(|v| (*v).into()).collect::<Vec<String>>();
    let command = Command::new(&aliases, "CalabazaEconomy command")
        .execute(Handler {
            app: app.clone(),
            op,
        })
        .then(
            CommandNode::argument("input", &ArgumentType::String(StringType::Greedy))
                .execute(Handler { app, op }),
        );
    context.register_command(command, permission);
}
impl CommandHandler for Handler {
    fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            return Err(fail("This command must be used in game."));
        };
        self.app.remember(&player).map_err(|e| fail(&e))?;
        let input = match args.get_value("input") {
            Arg::Simple(v) | Arg::Msg(v) => v,
            _ => String::new(),
        };
        let words = input.split_whitespace().collect::<Vec<_>>();
        let result = run_command(&self.app, &server, &player, self.op, &words);
        match result {
            Ok(msg) => {
                player.send_system_message(TextComponent::text(&msg), false);
                Ok(1)
            }
            Err(e) => Err(fail(&e)),
        }
    }
}
fn fail(s: &str) -> CommandError {
    CommandError::CommandFailed(TextComponent::text(s))
}
fn amount(raw: Option<&&str>) -> Result<i64, String> {
    raw.ok_or("missing amount")?
        .parse()
        .map_err(|_| "amount must be a whole number".into())
}
fn render(template: &str, values: &[(&str, String)]) -> String {
    values
        .iter()
        .fold(template.to_string(), |text, (key, value)| {
            text.replace(&format!("{{{key}}}"), value)
        })
}
fn run_command(
    app: &App,
    server: &Server,
    player: &pumpkin_plugin_api::Player,
    op: Op,
    words: &[&str],
) -> Result<String, String> {
    let actor = App::id(player);
    let symbol = app.config.economy.currency_symbol.clone();
    if matches!(op, Op::Balance) {
        let id = if let Some(name) = words.first() {
            app.resolve(server, name).ok_or("player not found")?.0
        } else {
            actor
        };
        let mut s = app.state.lock().unwrap_or_else(|e| e.into_inner());
        let bal = app.balance_of(&mut s, &id);
        return Ok(render(
            &app.config.messages.balance,
            &[("symbol", symbol), ("balance", bal.to_string())],
        ));
    }
    let target_name = *words.first().ok_or("missing player")?;
    let (target, target_display) = app.resolve(server, target_name).ok_or("player not found")?;
    let value = amount(words.get(1))?;
    app.check_amount(value)?;
    if matches!(op, Op::Pay) && target == actor && !app.config.economy.allow_self_pay {
        return Err("you cannot pay yourself".into());
    }
    let action = match op {
        Op::Pay => "pay",
        Op::Add => "admin_add",
        Op::Set => "admin_set",
        Op::Take => "admin_take",
        Op::Balance => unreachable!(),
    };
    let new_balance = app.mutate(|s| {
        let current = app.balance_of(s, &target);
        let next = match op {
            Op::Pay => {
                let from = app.balance_of(s, &actor);
                let debited = from.checked_sub(value).ok_or("balance overflow")?;
                if debited < app.config.economy.minimum_balance {
                    return Err("insufficient balance".into());
                }
                s.balances.insert(actor.clone(), debited);
                current.checked_add(value).ok_or("balance overflow")?
            }
            Op::Add => current.checked_add(value).ok_or("balance overflow")?,
            Op::Set => value,
            Op::Take => current.checked_sub(value).ok_or("balance overflow")?,
            Op::Balance => unreachable!(),
        };
        if next < app.config.economy.minimum_balance || next > app.config.economy.maximum_balance {
            return Err("resulting balance is outside configured limits".into());
        }
        s.balances.insert(target.clone(), next);
        s.audit.push_back(Audit {
            timestamp: App::now(),
            actor: actor.clone(),
            action: action.into(),
            account_id: target.clone(),
            amount: value,
            balance: next,
            transaction_id: None,
        });
        app.trim(s);
        Ok(next)
    })?;
    if matches!(op, Op::Pay) {
        if let Some(recipient) = server.get_player_by_name(&target_display) {
            recipient.send_system_message(
                TextComponent::text(&render(
                    &app.config.messages.received,
                    &[
                        ("symbol", symbol.clone()),
                        ("amount", value.to_string()),
                        ("sender", player.get_name()),
                    ],
                )),
                false,
            );
        }
        Ok(render(
            &app.config.messages.paid,
            &[
                ("target", target_display),
                ("symbol", symbol),
                ("amount", value.to_string()),
            ],
        ))
    } else {
        Ok(render(
            &app.config.messages.admin_changed,
            &[
                ("target", target_display),
                ("symbol", symbol),
                ("balance", new_balance.to_string()),
            ],
        ))
    }
}

fn process_ipc(app: &App, sender: &str, bytes: &[u8]) -> Result<Value, String> {
    let request: Value =
        serde_json::from_slice(bytes).map_err(|e| format!("invalid request: {e}"))?;
    if request.get("schema").and_then(Value::as_str) != Some("calabazabank.ipc") {
        return Err("unsupported schema".into());
    }
    if request.get("version").and_then(Value::as_u64) != Some(1) {
        return Err("unsupported schema version".into());
    }
    let action = request
        .get("action")
        .and_then(Value::as_str)
        .ok_or("missing action")?;
    let listed = app
        .config
        .security
        .allowed_plugins
        .iter()
        .any(|p| p.eq_ignore_ascii_case(sender));
    let mutation = matches!(action, "debit" | "credit" | "set" | "transfer");
    if mutation && !listed && !app.config.security.allow_unlisted_mutations {
        return Err("sender is not allowed to mutate balances".into());
    }
    if action == "balance" && !listed && !app.config.security.allow_unlisted_balance_reads {
        return Err("sender is not allowed to read balances".into());
    }
    if action == "health" {
        return Ok(
            json!({"schema":"calabazabank.ipc","version":1,"ok":true,"provider":"CalabazaEconomy","actions":["health","balance","debit","credit","set","transfer"]}),
        );
    }
    let account = request
        .get("account_id")
        .and_then(Value::as_str)
        .ok_or("missing account_id")?
        .to_string();
    if action == "balance" {
        let mut s = app.state.lock().unwrap_or_else(|e| e.into_inner());
        let balance = app.balance_of(&mut s, &account);
        return Ok(json!({"schema":"calabazabank.ipc","version":1,"ok":true,"balance":balance}));
    }
    if !mutation {
        return Err("unsupported action".into());
    }
    let value = request
        .get("amount")
        .and_then(Value::as_i64)
        .ok_or("missing integer amount")?;
    app.check_amount(value)?;
    let tx = request
        .get("transaction_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if app.config.security.require_transaction_id && tx.is_empty() {
        return Err("transaction_id is required".into());
    }
    let destination = request
        .get("destination_account_id")
        .and_then(Value::as_str)
        .map(str::to_string);
    let fingerprint = format!("{sender}|{action}|{account}|{destination:?}|{value}");
    app.mutate(|s|{if !tx.is_empty() && let Some(old)=s.transactions.get(&tx){if old.fingerprint!=fingerprint{return Err("transaction_id was already used for a different request".into())}return Ok(json!({"schema":"calabazabank.ipc","version":1,"ok":true,"balance":old.balances.get(&account).copied(),"balances":old.balances,"idempotent":true}))}
        let current=app.balance_of(s,&account);let next=match action{"debit"=>current.checked_sub(value),"credit"=>current.checked_add(value),"set"=>Some(value),"transfer"=>current.checked_sub(value),_=>None}.ok_or("balance overflow")?;if next<app.config.economy.minimum_balance||next>app.config.economy.maximum_balance{return Err("resulting balance is outside configured limits".into())}s.balances.insert(account.clone(),next);let mut balances=HashMap::from([(account.clone(),next)]);if action=="transfer"{let to=destination.clone().ok_or("missing destination_account_id")?;if to==account{return Err("source and destination accounts must differ".into())}let to_current=app.balance_of(s,&to);let to_next=to_current.checked_add(value).ok_or("balance overflow")?;if to_next>app.config.economy.maximum_balance{return Err("destination balance exceeds configured maximum".into())}s.balances.insert(to.clone(),to_next);balances.insert(to,to_next);}s.audit.push_back(Audit{timestamp:App::now(),actor:sender.into(),action:action.into(),account_id:account.clone(),amount:value,balance:next,transaction_id:if tx.is_empty(){None}else{Some(tx.clone())}});if !tx.is_empty(){s.transactions.insert(tx.clone(),TxResult{fingerprint:fingerprint.clone(),balances:balances.clone()});s.transaction_order.push_back(tx.clone())}app.trim(s);Ok(json!({"schema":"calabazabank.ipc","version":1,"ok":true,"balance":next,"balances":balances,"idempotent":false}))})
}
