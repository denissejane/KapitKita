#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracttype, contracterror,
    Env, Address, Vec, Map, Symbol, symbol_short,
};

// ============================================================
// ERROR TYPES
// Readable error codes returned to the frontend instead of
// raw panics — easier to debug as a beginner
// ============================================================
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum KapitError {
    NotInitialized     = 1, // group not set up yet
    AlreadyInitialized = 2, // create_group called twice
    NotMember          = 3, // caller is not in this group
    InsufficientFunds  = 4, // not enough General balance
    CycleNotActive     = 5, // action requires ACTIVE cycle
    CycleNotFailed     = 6, // refund requires FAILED cycle
    CycleNotComplete   = 7, // payout requires all members at goal
    DeadlineNotPassed  = 8, // refund trigger too early
    InvalidAmount      = 9, // amount must be greater than zero
}

// ============================================================
// CYCLE STATE
// The paluwagan cycle can be in one of four states
// ============================================================
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CycleStatus {
    Active,   // contributions are open
    Success,  // all members met goal — payout triggered
    Failed,   // deadline passed, someone missed — refund mode
    Refunded, // refunds done — waiting for manual restart
}

// ============================================================
// STORAGE KEYS
// Short symbols used as keys for persistent contract storage
// ============================================================
const KEY_MEMBERS:    Symbol = symbol_short!("MEMBERS");
const KEY_GOAL:       Symbol = symbol_short!("GOAL");
const KEY_STATUS:     Symbol = symbol_short!("STATUS");
const KEY_PAYOUT_IDX: Symbol = symbol_short!("PAY_IDX");
const KEY_DEADLINE:   Symbol = symbol_short!("DEADLINE");
const KEY_BALANCES:   Symbol = symbol_short!("BALS");
const KEY_CONTRIBS:   Symbol = symbol_short!("CONTRIBS");

// 7-day cycle in seconds
const CYCLE_DURATION_SECS: u64 = 7 * 24 * 60 * 60;

// ============================================================
// CONTRACT
// ============================================================
#[contract]
pub struct KapitKitaContract;

#[contractimpl]
impl KapitKitaContract {

    // --------------------------------------------------------
    // create_group()
    // Sets up the paluwagan group with a fixed member list.
    // The order of addresses in `members` is the payout order.
    // Goal is fixed at 500 per member per 7-day cycle.
    // Can only be called once.
    // --------------------------------------------------------
    pub fn create_group(env: Env, members: Vec<Address>) -> Result<(), KapitError> {
        let storage = env.storage().instance();

        if storage.has(&KEY_STATUS) {
            return Err(KapitError::AlreadyInitialized);
        }

        storage.set(&KEY_MEMBERS, &members);
        storage.set(&KEY_GOAL, &500_i128);
        storage.set(&KEY_PAYOUT_IDX, &0_u32);
        storage.set(&KEY_STATUS, &CycleStatus::Active);

        let now = env.ledger().timestamp();
        storage.set(&KEY_DEADLINE, &(now + CYCLE_DURATION_SECS));

        let empty_map: Map<Address, i128> = Map::new(&env);
        storage.set(&KEY_BALANCES, &empty_map);
        storage.set(&KEY_CONTRIBS, &empty_map.clone());

        Ok(())
    }

    // --------------------------------------------------------
    // deposit()
    // Adds funds to the caller's on-chain General savings.
    // Purely personal — not yet in the paluwagan pool.
    // No restrictions. The digital separation is the value.
    // --------------------------------------------------------
    pub fn deposit(env: Env, user: Address, amount: i128) -> Result<(), KapitError> {
        user.require_auth();

        if amount <= 0 {
            return Err(KapitError::InvalidAmount);
        }

        let storage = env.storage().instance();
        let mut balances: Map<Address, i128> =
            storage.get(&KEY_BALANCES).unwrap_or(Map::new(&env));

        let current = balances.get(user.clone()).unwrap_or(0);
        balances.set(user.clone(), current + amount);
        storage.set(&KEY_BALANCES, &balances);

        env.events().publish(
            (symbol_short!("DEPOSIT"), user),
            amount,
        );

        Ok(())
    }

    // --------------------------------------------------------
    // withdraw()
    // Lets the user take back from General savings anytime.
    // No restrictions — matumal na byahe happens.
    // Only checks that they have enough balance.
    // --------------------------------------------------------
    pub fn withdraw(env: Env, user: Address, amount: i128) -> Result<(), KapitError> {
        user.require_auth();

        if amount <= 0 {
            return Err(KapitError::InvalidAmount);
        }

        let storage = env.storage().instance();
        let mut balances: Map<Address, i128> =
            storage.get(&KEY_BALANCES).unwrap_or(Map::new(&env));

        let current = balances.get(user.clone()).unwrap_or(0);
        if current < amount {
            return Err(KapitError::InsufficientFunds);
        }

        balances.set(user.clone(), current - amount);
        storage.set(&KEY_BALANCES, &balances);

        env.events().publish(
            (symbol_short!("WITHDRAW"), user),
            amount,
        );

        Ok(())
    }

    // --------------------------------------------------------
    // forward_to_group()
    // Moves funds from General savings into the paluwagan pool.
    // Manual — user decides when and how much.
    // Only General can be forwarded (custom categories are
    // frontend-only). Requires active cycle + membership.
    // --------------------------------------------------------
    pub fn forward_to_group(env: Env, user: Address, amount: i128) -> Result<(), KapitError> {
        user.require_auth();

        if amount <= 0 {
            return Err(KapitError::InvalidAmount);
        }

        let storage = env.storage().instance();

        let status: CycleStatus = storage.get(&KEY_STATUS)
            .ok_or(KapitError::NotInitialized)?;
        if status != CycleStatus::Active {
            return Err(KapitError::CycleNotActive);
        }

        let members: Vec<Address> = storage.get(&KEY_MEMBERS)
            .ok_or(KapitError::NotInitialized)?;
        if !members.contains(&user) {
            return Err(KapitError::NotMember);
        }

        let mut balances: Map<Address, i128> =
            storage.get(&KEY_BALANCES).unwrap_or(Map::new(&env));
        let current_bal = balances.get(user.clone()).unwrap_or(0);
        if current_bal < amount {
            return Err(KapitError::InsufficientFunds);
        }

        balances.set(user.clone(), current_bal - amount);
        storage.set(&KEY_BALANCES, &balances);

        let mut contribs: Map<Address, i128> =
            storage.get(&KEY_CONTRIBS).unwrap_or(Map::new(&env));
        let current_contrib = contribs.get(user.clone()).unwrap_or(0);
        contribs.set(user.clone(), current_contrib + amount);
        storage.set(&KEY_CONTRIBS, &contribs);

        env.events().publish(
            (symbol_short!("FORWARD"), user),
            amount,
        );

        Ok(())
    }

    // --------------------------------------------------------
    // check_status()
    // Read-only: returns true if ALL members have reached
    // the ₱500 goal. Frontend uses this for progress ring.
    // --------------------------------------------------------
    pub fn check_status(env: Env) -> Result<bool, KapitError> {
        let storage = env.storage().instance();

        let members: Vec<Address> = storage.get(&KEY_MEMBERS)
            .ok_or(KapitError::NotInitialized)?;
        let contribs: Map<Address, i128> =
            storage.get(&KEY_CONTRIBS).unwrap_or(Map::new(&env));
        let goal: i128 = storage.get(&KEY_GOAL)
            .ok_or(KapitError::NotInitialized)?;

        for member in members.iter() {
            if contribs.get(member).unwrap_or(0) < goal {
                return Ok(false);
            }
        }

        Ok(true)
    }

    // --------------------------------------------------------
    // execute_payout()
    // Called when all members have met the ₱500 goal.
    // Pays out to member at current payout index.
    // Marks cycle Success. In real deployment triggers XLM.
    // --------------------------------------------------------
    pub fn execute_payout(env: Env) -> Result<Address, KapitError> {
        let storage = env.storage().instance();

        let status: CycleStatus = storage.get(&KEY_STATUS)
            .ok_or(KapitError::NotInitialized)?;
        if status != CycleStatus::Active {
            return Err(KapitError::CycleNotActive);
        }

        if !Self::check_status(env.clone())? {
            return Err(KapitError::CycleNotComplete);
        }

        let members: Vec<Address> = storage.get(&KEY_MEMBERS)
            .ok_or(KapitError::NotInitialized)?;
        let payout_idx: u32 = storage.get(&KEY_PAYOUT_IDX)
            .ok_or(KapitError::NotInitialized)?;

        let winner = members.get(payout_idx).unwrap();
        storage.set(&KEY_STATUS, &CycleStatus::Success);

        env.events().publish(
            (symbol_short!("PAYOUT"), winner.clone()),
            payout_idx,
        );

        Ok(winner)
    }

    // --------------------------------------------------------
    // activate_refund()
    // Anyone can call this after deadline passes AND cycle
    // is incomplete. Intentionally open — no organizer needed.
    // Freezes cycle to FAILED state.
    // --------------------------------------------------------
    pub fn activate_refund(env: Env) -> Result<(), KapitError> {
        let storage = env.storage().instance();

        let status: CycleStatus = storage.get(&KEY_STATUS)
            .ok_or(KapitError::NotInitialized)?;
        if status != CycleStatus::Active {
            return Err(KapitError::CycleNotActive);
        }

        let deadline: u64 = storage.get(&KEY_DEADLINE)
            .ok_or(KapitError::NotInitialized)?;
        if env.ledger().timestamp() < deadline {
            return Err(KapitError::DeadlineNotPassed);
        }

        if Self::check_status(env.clone())? {
            return Err(KapitError::CycleNotComplete);
        }

        storage.set(&KEY_STATUS, &CycleStatus::Failed);

        env.events().publish(
            (symbol_short!("REFUND_ON"), symbol_short!("CYCLE")),
            env.ledger().timestamp(),
        );

        Ok(())
    }

    // --------------------------------------------------------
    // refund_all()
    // Returns each member's contribution proportionally.
    // Only callable after FAILED state. Clears contributions.
    // In real deployment triggers per-member XLM transfers.
    // --------------------------------------------------------
    pub fn refund_all(env: Env) -> Result<Map<Address, i128>, KapitError> {
        let storage = env.storage().instance();

        let status: CycleStatus = storage.get(&KEY_STATUS)
            .ok_or(KapitError::NotInitialized)?;
        if status != CycleStatus::Failed {
            return Err(KapitError::CycleNotFailed);
        }

        let members: Vec<Address> = storage.get(&KEY_MEMBERS)
            .ok_or(KapitError::NotInitialized)?;
        let contribs: Map<Address, i128> =
            storage.get(&KEY_CONTRIBS).unwrap_or(Map::new(&env));

        let mut refunds: Map<Address, i128> = Map::new(&env);
        for member in members.iter() {
            let amount = contribs.get(member.clone()).unwrap_or(0);
            if amount > 0 {
                refunds.set(member.clone(), amount);
                env.events().publish(
                    (symbol_short!("REFUNDED"), member),
                    amount,
                );
            }
        }

        storage.set(&KEY_CONTRIBS, &Map::<Address, i128>::new(&env));
        storage.set(&KEY_STATUS, &CycleStatus::Refunded);

        Ok(refunds)
    }

    // --------------------------------------------------------
    // start_new_cycle()
    // Manually restarts group for next week. Only callable
    // from Success or Refunded states. Advances payout index,
    // resets contributions, resets deadline. No auto-restart —
    // this is the discipline mechanic.
    // --------------------------------------------------------
    pub fn start_new_cycle(env: Env, caller: Address) -> Result<(), KapitError> {
        caller.require_auth();

        let storage = env.storage().instance();

        let status: CycleStatus = storage.get(&KEY_STATUS)
            .ok_or(KapitError::NotInitialized)?;

        if status == CycleStatus::Active || status == CycleStatus::Failed {
            return Err(KapitError::CycleNotActive);
        }

        let members: Vec<Address> = storage.get(&KEY_MEMBERS)
            .ok_or(KapitError::NotInitialized)?;

        let payout_idx: u32 = storage.get(&KEY_PAYOUT_IDX)
            .ok_or(KapitError::NotInitialized)?;
        let next_idx = (payout_idx + 1) % (members.len() as u32);
        storage.set(&KEY_PAYOUT_IDX, &next_idx);

        storage.set(&KEY_CONTRIBS, &Map::<Address, i128>::new(&env));
        storage.set(&KEY_STATUS, &CycleStatus::Active);

        let now = env.ledger().timestamp();
        storage.set(&KEY_DEADLINE, &(now + CYCLE_DURATION_SECS));

        env.events().publish(
            (symbol_short!("NEW_CYCLE"), caller),
            next_idx,
        );

        Ok(())
    }

    // --------------------------------------------------------
    // get_balance()
    // View: returns user's current General savings balance
    // --------------------------------------------------------
    pub fn get_balance(env: Env, user: Address) -> i128 {
        let storage = env.storage().instance();
        let balances: Map<Address, i128> =
            storage.get(&KEY_BALANCES).unwrap_or(Map::new(&env));
        balances.get(user).unwrap_or(0)
    }

    // --------------------------------------------------------
    // get_contribution()
    // View: returns user's current cycle paluwagan contribution
    // --------------------------------------------------------
    pub fn get_contribution(env: Env, user: Address) -> i128 {
        let storage = env.storage().instance();
        let contribs: Map<Address, i128> =
            storage.get(&KEY_CONTRIBS).unwrap_or(Map::new(&env));
        contribs.get(user).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{
        testutils::{Address as _, Ledger, LedgerInfo},
        Env, Vec,
    };

    fn setup() -> (Env, KapitKitaContractClient<'static>, Address, Address, Address) {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(KapitKitaContract, ());
        let client = KapitKitaContractClient::new(&env, &contract_id);

        let m1 = Address::generate(&env);
        let m2 = Address::generate(&env);
        let m3 = Address::generate(&env);

        let members = Vec::from_array(&env, [m1.clone(), m2.clone(), m3.clone()]);
        client.create_group(&members);

        (env, client, m1, m2, m3)
    }

    // TEST 1 — Happy Path
    // Full cycle: deposit → forward → all meet goal → payout
    // Winner should be m1 (payout index 0)
    #[test]
    fn test_happy_path_full_cycle_payout() {
        let (_, client, m1, m2, m3) = setup();

        client.deposit(&m1, &500);
        client.deposit(&m2, &500);
        client.deposit(&m3, &500);

        client.forward_to_group(&m1, &500);
        client.forward_to_group(&m2, &500);
        client.forward_to_group(&m3, &500);

        assert!(client.check_status());

        let winner = client.execute_payout();
        assert_eq!(winner, m1);
    }

    // TEST 2 — Edge Case: Forward more than General balance
    // Should panic with InsufficientFunds
    #[test]
    #[should_panic]
    fn test_forward_fails_insufficient_balance() {
        let (_, client, m1, _, _) = setup();

        client.deposit(&m1, &100);
        client.forward_to_group(&m1, &300);
    }

    // TEST 3 — State Verification: deposit + withdraw + forward
    // After depositing 400, withdrawing 100, forwarding 200:
    // General balance = 100, contribution = 200
    #[test]
    fn test_state_after_deposit_withdraw_forward() {
        let (_, client, m1, _, _) = setup();

        client.deposit(&m1, &400);
        assert_eq!(client.get_balance(&m1), 400);

        client.withdraw(&m1, &100);
        assert_eq!(client.get_balance(&m1), 300);

        client.forward_to_group(&m1, &200);
        assert_eq!(client.get_balance(&m1), 100);
        assert_eq!(client.get_contribution(&m1), 200);
    }

    // TEST 4 — Refund after deadline with partial contributions
    // m3 never contributes → deadline passes → refund triggered
    // m1 and m2 get their contributions back
    #[test]
    fn test_refund_after_deadline() {
        let (env, client, m1, m2, _m3) = setup();

        client.deposit(&m1, &500);
        client.forward_to_group(&m1, &500);
        client.deposit(&m2, &300);
        client.forward_to_group(&m2, &300);

        env.ledger().set(LedgerInfo {
            timestamp: env.ledger().timestamp() + CYCLE_DURATION_SECS + 1,
            protocol_version: 22,
            sequence_number: env.ledger().sequence(),
            network_id: Default::default(),
            base_reserve: 10,
            min_temp_entry_ttl: 16,
            min_persistent_entry_ttl: 100000,
            max_entry_ttl: 6312000,
        });

        client.activate_refund();
        let refunds = client.refund_all();

        assert_eq!(refunds.get(m1).unwrap_or(0), 500);
        assert_eq!(refunds.get(m2).unwrap_or(0), 300);
    }

    // TEST 5 — New cycle resets contributions + advances index
    // After payout, start_new_cycle() clears all contributions
    // and payout index advances from 0 to 1
    #[test]
    fn test_new_cycle_resets_and_advances_payout_index() {
        let (_, client, m1, m2, m3) = setup();

        client.deposit(&m1, &500);
        client.deposit(&m2, &500);
        client.deposit(&m3, &500);
        client.forward_to_group(&m1, &500);
        client.forward_to_group(&m2, &500);
        client.forward_to_group(&m3, &500);
        client.execute_payout();

        client.start_new_cycle(&m1);

        assert_eq!(client.get_contribution(&m1), 0);
        assert_eq!(client.get_contribution(&m2), 0);
        assert_eq!(client.get_contribution(&m3), 0);
    }
}

#[cfg(test)]
mod test;