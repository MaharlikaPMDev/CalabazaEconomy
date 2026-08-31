# Changelog

## 0.1.0

- Added configurable UUID-backed player balances and persistent atomic storage.
- Added `/balance`, `/pay`, `/addmoney`, `/setmoney`, and `/takemoney` with separate user, payment, and administrator permissions.
- Added the versioned `calabazabank.ipc` contract with health, balance, debit, credit, set, and atomic transfer actions.
- Added sender allowlisting, transaction and balance limits, audit retention, idempotent transaction IDs, and rollback on failed operations.
- Added CalabazaFactions configuration and third-party consumer examples.
