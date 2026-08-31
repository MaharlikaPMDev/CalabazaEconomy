# CalabazaEconomy

Configurable, persistent economy provider for PumpkinMC. Player accounts use UUIDs internally, while remembered names support offline admin operations.

## Commands and permissions

- `/balance [player]` (`/bal`) — `CalabazaEconomy:command.use`
- `/pay <player> <amount>` — `CalabazaEconomy:command.pay`
- `/addmoney <player> <amount>` — `CalabazaEconomy:command.admin`
- `/setmoney <player> <amount>` — `CalabazaEconomy:command.admin`
- `/takemoney <player> <amount>` — `CalabazaEconomy:command.admin`

The admin permission defaults to operator level 3. Amounts are integer minor units and are checked against configured transaction and balance limits. State saves atomically with a backup after every mutation.

## CalabazaFactions setup

Set the following in the Factions configuration:

```toml
[economy]
mode = "external"
external_plugin = "CalabazaEconomy"
```

`CalabazaFactions` is allowlisted in the default Economy configuration.

## Plugin API

Plugins send UTF-8 JSON to provider ID `CalabazaEconomy`. See [docs/API.md](docs/API.md) and [examples/consumer.rs](examples/consumer.rs). Mutation calls require unique transaction IDs by default and are idempotent, so safe retries cannot apply money twice.

## Build

```text
cargo test
cargo clippy --target wasm32-wasip2 --all-targets -- -D warnings
cargo build --release --locked --target wasm32-wasip2
```
