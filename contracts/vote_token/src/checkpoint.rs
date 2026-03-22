#![no_std]
use soroban_sdk::{contracttype, Env, Address, Vec};

#[contracttype]
pub struct Checkpoint {
    /// The ledger sequence at which this checkpoint was written.
    pub from_ledger: u32,
    /// Voting power (raw token balance) at this checkpoint.
    pub votes: u128,
}

/// Binary search over a Vec<Checkpoint> for the most recent entry
/// at or before `target_ledger`. Returns 0 if no checkpoint exists
/// at or before the target.
///
/// This is called on every vote cast — must be O(log n).
pub fn binary_search_checkpoint(
    _checkpoints: &Vec<Checkpoint>,
    _target_ledger: u32,
) -> u128 {
    todo!(
        "Standard binary search: if checkpoints[mid].from_ledger <= target,
         record as best candidate and search right half; else search left half.
         Return best candidate's votes, or 0 if none found."
    )
}