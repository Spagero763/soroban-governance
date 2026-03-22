#![no_std]
use soroban_sdk::{Address, Env, Map};

/// Traverse the delegation chain starting from `account` and return
/// the terminal delegatee (the end of the chain).
///
/// Max depth: 8. If depth is exceeded, returns the node at depth 8.
/// Cycle detection: at each hop, check if we've seen this address before.
/// If a cycle is detected, return an error — the delegating transaction
/// should have been rejected at delegation time, so this indicates a bug.
///
/// This is O(depth) cross-storage reads per call.
pub fn resolve_delegatee(
    _env: &Env,
    _account: &Address,
    _delegation_map: &Map<Address, Address>,
) -> Address {
    todo!("DFS traversal with visited-set cycle detection, depth cap at 8")
}

/// Check if adding `delegatee` to account's chain would create a cycle.
/// Called during `delegate()` before writing to storage.
/// Returns true if a cycle would be created.
pub fn would_create_cycle(
    _env: &Env,
    _account: &Address,
    _new_delegatee: &Address,
    _delegation_map: &Map<Address, Address>,
) -> bool {
    todo!("Walk up from new_delegatee — if we encounter account, it's a cycle")
}