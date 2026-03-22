#![no_std]
use soroban_sdk::{contracttype, Address, Bytes, BytesN, Vec};

#[contracttype]
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum ProposalState {
    Pending,           // before vote_start
    Active,            // voting open
    Succeeded,         // quorum + majority met, awaiting queue
    Defeated,          // majority voted against
    QuorumNotReached,  // voting ended but quorum threshold unmet
    Queued,            // in timelock
    Executed,          // successfully executed
    Cancelled,         // proposer or guardian cancelled
    Vetoed,            // veto_guardian exercised veto
    Expired,           // queued but not executed before expiry
}

#[contracttype]
pub struct ProposalCore {
    pub id: u64,
    pub proposer: Address,
    /// Contracts to call on execution, in order.
    pub targets: Vec<Address>,
    /// Encoded (function_name + args) per target. Parallel to targets.
    pub calldata: Vec<Bytes>,
    /// XLM (in stroops) to forward to each target. Parallel to targets.
    pub values: Vec<i128>,
    /// SHA-256 of the description string (not stored on-chain to save storage).
    pub description_hash: BytesN<32>,
    pub vote_start: u32,   // ledger sequence
    pub vote_end: u32,
    pub eta: u64,          // earliest execution unix timestamp post-queue
    pub for_votes: u128,
    pub against_votes: u128,
    pub abstain_votes: u128,
    pub state: ProposalState,
}