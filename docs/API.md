# CalabazaEconomy IPC API

Provider: `CalabazaEconomy`  
Schema: `calabazabank.ipc`  
Version: `1`

All requests and responses are UTF-8 JSON. UUID strings are recommended for account IDs. Successful responses have `ok: true`; rejected requests have `ok: false` and an `error` string.

```json
{"schema":"calabazabank.ipc","version":1,"action":"health"}
{"schema":"calabazabank.ipc","version":1,"action":"balance","account_id":"player-uuid"}
{"schema":"calabazabank.ipc","version":1,"action":"debit","account_id":"player-uuid","amount":100,"transaction_id":"plugin:purchase:42","reason":"purchase"}
{"schema":"calabazabank.ipc","version":1,"action":"credit","account_id":"player-uuid","amount":100,"transaction_id":"plugin:reward:42","reason":"reward"}
{"schema":"calabazabank.ipc","version":1,"action":"set","account_id":"player-uuid","amount":100,"transaction_id":"plugin:correction:42","reason":"correction"}
{"schema":"calabazabank.ipc","version":1,"action":"transfer","account_id":"source-uuid","destination_account_id":"target-uuid","amount":100,"transaction_id":"plugin:transfer:42","reason":"trade"}
```

`balance` is read-only. `debit`, `credit`, `set`, and `transfer` are mutation actions controlled by the sender allowlist. `transfer` changes both accounts in one persisted operation. Reusing a transaction ID with the identical request returns the recorded result; reusing it with different parameters is rejected.

Security note: enabling unlisted mutations makes every installed plugin capable of changing balances. Prefer adding trusted plugin IDs to `security.allowed_plugins`.
