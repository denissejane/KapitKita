# KapitKita

> KapitKita is the only app that turns a 100-year-old Filipino savings tradition into a trustless, on-chain social contract — because saving alone is hard, but letting your *barkada* down is harder.

Personal digital savings wallet + Soroban-enforced *paluwagan* for unbanked daily wage earners in the Philippines.

---

## Problem

Millions of unbanked daily wage earners in the Philippines have no access to formal financial tools. A tricycle driver earning ₱400–₱600/day has no savings account, no safety net, and no way to build financial discipline — while the informal *paluwagan* groups they rely on collapse the moment one member disappears with the pot.

## Solution

KapitKita gives daily wage earners a Stellar-powered micro-savings wallet and a Soroban-enforced *paluwagan*. Save in small amounts, withdraw anytime, and forward funds into a group savings cycle where a smart contract — not a person — holds the money and enforces the rules.

---

## Demo Flow (2 minutes)

1. Connect Freighter wallet (testnet)
2. Deposit ₱50 into General savings
3. Withdraw ₱20 (slow day — *matumal*)
4. Forward ₱50 to paluwagan pool
5. All members hit ₱500 → payout releases to next member in locked order
6. Missed deadline → anyone triggers refund → contributions returned proportionally

---

## Architecture

```
Browser (React + Vite)
  |-- Freighter Wallet API      (signing)
  |-- @stellar/stellar-sdk      (transaction building, RPC)
  |-- Soroban RPC               (on-chain reads and writes)

Stellar Testnet
  |-- KapitKita Soroban Contract (savings + paluwagan cycle logic)
  |-- XLM                        (micro-deposits, payouts, refunds)
```

No backend server. All savings and group state lives on-chain.

---

## Project Structure

```
kapit-kita/
├── contracts/
│   ├── src/
│   │   ├── lib.rs              # Soroban contract
│   │   └── test.rs             # 5 contract tests
│   └── Cargo.toml
├── frontend/
│   ├── src/
│   │   ├── lib/
│   │   │   ├── stellar.ts      # Contract invocations, balance reads
│   │   │   ├── freighter.ts    # Wallet connect and signing
│   │   │   └── config.ts       # Environment constants
│   │   ├── views/              # Page-level components
│   │   ├── components/         # Shared UI components
│   │   ├── types/              # TypeScript interfaces
│   │   └── styles/             # Global CSS design system
│   └── .env                    # Environment variables
└── README.md
```

---

## Stellar Features Used

| Feature | Usage |
|---|---|
| Soroban smart contracts | Savings logic, paluwagan cycle enforcement, payout, refund |
| XLM transfers | Micro-deposits (₱20–₱500), group payouts, proportional refunds |
| Trustlines | Optional group membership token for verified member onboarding |

---

## Smart Contract

Deployed on Stellar testnet:
```
<YOUR_CONTRACT_ID>
```

### Contract Functions

| Function | Caller | Description |
|---|---|---|
| `create_group(members)` | Any | Sets up group with fixed member list and payout order |
| `deposit(user, amount)` | User | Adds to General savings |
| `withdraw(user, amount)` | User | Withdraws anytime — no restrictions |
| `forward_to_group(user, amount)` | User | Moves General savings into the paluwagan pool |
| `check_status()` | Anyone | Returns true if all members hit ₱500 goal |
| `execute_payout()` | Anyone | Sends pool to next member in locked order |
| `activate_refund()` | Anyone | Freezes cycle after deadline passes |
| `refund_all()` | Anyone | Returns each member's contribution proportionally |
| `start_new_cycle(caller)` | Member | Resets contributions, advances payout index |
| `get_balance(user)` | Anyone | View current General savings balance |
| `get_contribution(user)` | Anyone | View current cycle contribution |

### Cycle Status Lifecycle

```
Active --> Success  (all members met goal → execute_payout)
       --> Failed   (deadline passed → activate_refund)
       --> Refunded (refund_all done → start_new_cycle)
```

---

## Prerequisites

**For the smart contract:**
- Rust (latest stable)
- Soroban CLI v22+
- Stellar testnet account funded via Friendbot

**For the frontend:**
- Node.js 18+
- Freighter browser extension set to Testnet
- Testnet XLM (for gas)

---

## Setup

### Smart Contract

```bash
# Build
soroban contract build

# Test
cargo test

# Deploy to testnet
soroban keys generate --global deployer --network testnet
soroban contract deploy \
  --wasm target/wasm32-unknown-unknown/release/kapit_kita.wasm \
  --source deployer \
  --network testnet
```

### Frontend

```bash
cd frontend
npm install
npm run dev
```

The app runs at `http://localhost:5173`.

**Environment variables** (`.env`):

```env
VITE_CONTRACT_ID=<deployed contract ID>
VITE_NETWORK=testnet
VITE_STELLAR_RPC_URL=https://soroban-testnet.stellar.org
```

---

## Sample CLI Invocations

```bash
# Create a paluwagan group
soroban contract invoke \
  --id <CONTRACT_ID> \
  --source YOUR_SECRET_KEY \
  --network testnet \
  -- create_group \
  --members '["GABC...1","GABC...2","GABC...3"]'

# Deposit to General savings
soroban contract invoke \
  --id <CONTRACT_ID> \
  --source YOUR_SECRET_KEY \
  --network testnet \
  -- deposit \
  --user GABC...1 \
  --amount 500

# Withdraw from General savings
soroban contract invoke \
  --id <CONTRACT_ID> \
  --source YOUR_SECRET_KEY \
  --network testnet \
  -- withdraw \
  --user GABC...1 \
  --amount 100

# Forward to paluwagan pool
soroban contract invoke \
  --id <CONTRACT_ID> \
  --source YOUR_SECRET_KEY \
  --network testnet \
  -- forward_to_group \
  --user GABC...1 \
  --amount 500

# Check if cycle is complete
soroban contract invoke \
  --id <CONTRACT_ID> \
  --network testnet \
  -- check_status

# Execute payout
soroban contract invoke \
  --id <CONTRACT_ID> \
  --source YOUR_SECRET_KEY \
  --network testnet \
  -- execute_payout

# Activate refund (open to anyone after deadline)
soroban contract invoke \
  --id <CONTRACT_ID> \
  --source YOUR_SECRET_KEY \
  --network testnet \
  -- activate_refund

# Refund all contributions
soroban contract invoke \
  --id <CONTRACT_ID> \
  --source YOUR_SECRET_KEY \
  --network testnet \
  -- refund_all

# Start new cycle
soroban contract invoke \
  --id <CONTRACT_ID> \
  --source YOUR_SECRET_KEY \
  --network testnet \
  -- start_new_cycle \
  --caller GABC...1
```

---

## Target Users

Unbanked tricycle drivers, street vendors, and daily wage earners in Mandaluyong City and Metro Manila earning ₱300–₱700/day. They have no bank account, no savings app built for their income range, and no safe way to run a *paluwagan*. KapitKita meets them where they are — ₱20 at a time.

---

## Why Stellar

Sub-cent fees make ₱20 microtransactions viable for the first time — the exact price point this user base lives at. 5-second finality. The Soroban smart contract replaces the organizer entirely: no one can run away with the pot, contributions are enforced by code, and every transaction is permanently on-chain.

---

## License

MIT © 2026 KapitKita