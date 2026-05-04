# GigProof

> Milestone-based USDC escrow for student freelancers in Southeast Asia — built on Stellar Soroban.

---

## Problem

A 20-year-old Filipino CS student freelancing loses 15–30% of ₱8,000/project earnings to platform fees and waits 7–14 days for payouts, making it impossible to cover tuition deadlines on time.

## Solution

GigProof lets a student create a Soroban escrow invoice that a client funds in USDC. Funds auto-release upon client approval — no middleman, settlement in seconds, fees under $0.01.

---

## Stellar Features Used

| Feature | Purpose |
|---|---|
| USDC transfers | Stable, dollar-pegged payment |
| Soroban smart contracts | Escrow hold, milestone release, dispute flag |
| Trustlines | Client wallet must hold USDC before funding |

---

## Vision & Purpose

GigProof removes the two biggest barriers for student freelancers in SEA:

1. **Platform fees (15–30%)** that eat into tuition money
2. **Payment delays (7–14 days)** that cause enrollment failures

Settling on Stellar in seconds for fractions of a cent gives students the same payment certainty that credit card merchants take for granted — without requiring a bank account.

---

## Timeline

| Day | Goal |
|---|---|
| 1 | Scaffold contract, `create_invoice`, `fund_invoice` |
| 2 | `submit_work`, `approve_invoice`, `dispute_invoice` |
| 3 | 5 tests passing, deploy to testnet |
| 4 | Web UI integration |
| 5 | Demo polish & pitch |

---

## Prerequisites

```bash
# Rust with Wasm target
rustup target add wasm32-unknown-unknown

# Stellar CLI (≥ 22.x matches SDK 22)
cargo install --locked stellar-cli
```

> **Note:** This project uses `soroban-sdk 22.0.0` which ships the
> `#[contractevent]` macro. Make sure your `stellar-cli` version matches.

---

## Build

```bash
stellar contract build --manifest-path Cargo.toml
# Output: target/wasm32v1-none/release/gig_proof.wasm
```

---

## Test

```bash
cargo test
# Expected output:
# test tests::test_happy_path_full_invoice_flow          ... ok
# test tests::test_unauthorized_address_cannot_approve   ... ok
# test tests::test_state_after_funding                   ... ok
# test tests::test_dispute_locks_funds                   ... ok
# test tests::test_cannot_double_fund_invoice            ... ok
```

---

## Deploy to Testnet

```bash
# 1. Create and fund an identity
stellar keys generate --global alice --network testnet
stellar keys fund alice --network testnet

# 2. Deploy
stellar contract deploy \
  --wasm target/wasm32v1-none/release/gig_proof.wasm \
  --source alice \
  --network testnet \
  --alias gigproof-testnet
# Prints: CONTRACT_ID
```

> **Tip — timeout on first deploy?** This is a known testnet issue.
> The transaction usually lands anyway. Wait ~30 seconds, then run:
> ```bash
> stellar contract id --alias gigproof-testnet --network testnet
> ```
> If it prints an ID, the deploy succeeded. Re-run the deploy command
> only if the ID is absent.

---

## Sample CLI Invocations

Replace placeholders with real values from your deployment.

### 1 — Student creates an invoice

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source alice \
  --network testnet \
  -- \
  create_invoice \
  --student <STUDENT_ADDRESS> \
  --client <CLIENT_ADDRESS> \
  --token <USDC_TOKEN_ADDRESS> \
  --amount 100_0000000 \
  --description "Build landing page MVP"
# Returns: 0  (invoice_id)
```

### 2 — Client funds the escrow

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source client-key \
  --network testnet \
  -- \
  fund_invoice \
  --invoice_id 0
```

### 3 — Student submits work

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source alice \
  --network testnet \
  -- \
  submit_work \
  --invoice_id 0
```

### 4 — Client approves → USDC released to student

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source client-key \
  --network testnet \
  -- \
  approve_invoice \
  --invoice_id 0
```

### 5 — Read invoice state

```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --network testnet \
  -- \
  get_invoice \
  --invoice_id 0
```

---

## Project Structure

```
gigproof/
├── Cargo.toml
├── README.md
└── src/
    ├── lib.rs      # Soroban contract
    └── test.rs     # 5 unit tests
```

---

## Changelog

| Version | Change |
|---|---|
| 0.1.0 | Initial release with `env.events().publish()` |
| 0.1.1 | Replaced deprecated `publish` with `#[contractevent]` macro; bumped SDK to 22.x |

---

## License

MIT

contract

https://stellar.expert/explorer/testnet/tx/9e2a4b6d3b11d7f5351fef0181065d17661afa7e5e448765a9639d5e1900b8bb
https://lab.stellar.org/r/testnet/contract/CD4QGWAORUAU7FRIWJIPVBNHZ7AQM3CTPUXH6NAPP2THQQOXA6OEJBPC