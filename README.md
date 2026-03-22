# soroban-governance

Drop-in on-chain governance for any Soroban protocol.
Token-weighted and quadratic voting. Transitive delegate chains with cycle detection.
Timelock executor with predecessor chaining. Veto guardian with time-boxed override.

---

## Design Decisions Worth Understanding

### Why Checkpoint-Based Voting Power

Without snapshots, a whale could buy tokens, vote on a proposal, sell the tokens,
and repeat. Snapshot at `vote_start - 1` means voting power is locked at the
ledger before voting begins — any transfers after that point don't count.

Each transfer writes a `Checkpoint { from_ledger, votes }` to both sender and
receiver's checkpoint vecs. `get_past_votes(account, target_ledger)` binary-searches
for the most recent checkpoint at or before `target_ledger`. Cost: O(log n) per vote.

### Why Transitive Delegation Has a Depth Cap

Unbounded chain traversal is a denial-of-service vector. A malicious actor
could build a delegation chain of thousands of hops, causing any `get_votes()`
call for an account near the base to hit the instruction limit. Depth cap = 8
is generous enough for practical use (A → B → C → D → E is depth 4) and
makes the worst-case instruction cost bounded and predictable.

### Why a Veto Guardian

Pure on-chain governance can be captured. If a protocol's token distribution
is skewed, a single large holder can pass malicious proposals. The veto guardian
is a short-term safeguard — typically a multisig of core contributors — that can
block proposals within a time window after they're queued. The guardian cannot
*pass* proposals (no governance power), only block them. The guardian itself
is replaceable by governance vote, so the community can remove it when
decentralization is sufficient.

---

## Proposal Lifecycle
```
Pending ──(vote_start passes)──▶ Active
                                    │
              ┌─────────────────────┼────────────────────┐
              ▼                     ▼                     ▼
         Succeeded            Defeated            QuorumNotReached
              │
         queue()
              │
           Queued ──(veto_guardian.veto())──▶ Vetoed
              │
         ┌────┴────┐
         ▼         ▼
      Executed   Expired  (eta + grace_period passed without execute)
```

`cancel()` is available from `Pending` or `Active` by the proposer only.

---

## 🌊 Drips Wave Program

Register at [drips.network](https://www.drips.network) → connect wallet → Claim GitHub.

| Label | Reward |
|---|---|
| `drips:trivial` | $15 – $50 |
| `drips:medium` | $100 – $300 |
| `drips:high` | $350 – $900 |

**SLA:** 7 / 14 / 21 days. One active claim per contributor.
All PRs require passing CI + `Closes #N` in description.
`drips:high` PRs require two maintainer reviews.

---

## Issues

### `drips:trivial`

---

**#1 — `[BUG]` Identical proposals can be submitted multiple times**

Calling `propose()` twice with the same `targets`, `calldata`, and
`description_hash` creates two separate proposals with different IDs.
This is a spam vector and causes voter confusion.

The `proposalId` in Compound Governor-style contracts is deterministically
derived: `hash(targets || calldatas || description_hash)`. Implement this
here — compute a `proposal_hash` on `propose()` and reject with
`GovernorError::ProposalAlreadyExists` if it already exists in storage.

Add a test: submit the same proposal twice, assert second call fails.

---

**#2 — `[BUG]` `cast_vote()` panics instead of returning an error when proposal is `Pending`**

**Reproduction:** Deploy governor → call `propose()` → immediately call
`cast_vote()` before `vote_start` ledger → contract panics with
`HostError: Value not found` instead of returning
`GovernorError::VotingNotStarted`.

The state check exists in the code but runs after the storage read that
panics. Reorder the state validation to happen first. Add error variant
`GovernorError::VotingNotStarted`. Add a test for this exact reproduction.

---

**#3 — `[DOCS]` Voting power snapshot mechanism is not explained anywhere**

A developer integrating this governance module needs to understand:
- When is the snapshot taken (which ledger)?
- Why is it `vote_start - 1` and not `vote_start`?
- What happens if a user acquires tokens between proposal creation and vote_start?
- What does `get_past_votes` return for an address that has never transferred tokens?

None of this is documented. Add a `## Voting Power & Snapshots` section to
the README and inline rustdoc to `vote_token::get_past_votes()` and
`governor::cast_vote()` explaining the snapshot mechanics with examples.

---

**#4 — `[CI]` WASM build not verified in CI — contracts compile locally but artifacts are never checked**

`cargo test` runs the x86 test build. It does not verify that contracts compile
to WASM. It is possible for a contract to pass all tests but fail the WASM build
(e.g. due to `std`-only crate imports that work in test builds but fail with
`wasm32-unknown-unknown` target).

Add a CI job: `cargo build --target wasm32-unknown-unknown --release --workspace`.
This must be a separate job from `cargo test` so WASM failures are immediately
distinguishable in the CI output.

---

**#5 — `[CHORE]` `ProposalState` is represented as `u8` in storage — replace with typed enum**

Searching the codebase for `proposal.state == 1` or `proposal.state == 3`
is unreadable. The `ProposalState` enum exists in `types.rs` but the stored
value in `ProposalCore` is still `u8`.

Change `ProposalCore.state` from `u8` to `ProposalState`. Update all match
expressions. Add `impl core::fmt::Display for ProposalState` that returns
human-readable strings for use in event logs. No behavior change — purely a
type safety improvement.

---

**#6 — `[DX]` Add `scripts/propose/create_test_proposal.ts` for testnet smoke testing**

New contributors have no way to test the full governance flow without writing
their own scripts from scratch. Add a script that:

1. Reads `GOVERNOR_CONTRACT_ID` and `VOTE_TOKEN_CONTRACT_ID` from `.env`
2. Delegates voting power to self (in case not yet done)
3. Creates a minimal no-op proposal (calls a view function as the target)
4. Prints the proposal ID and its vote_start ledger
5. Waits for vote_start, casts a `For` vote
6. Prints the current vote tally

Should be runnable as `npm run propose:test` on testnet with no args.

---

### `drips:medium`

---

**#7 — `[FEATURE]` Quadratic voting mode — sqrt of token balance, not raw balance**

Token-weighted governance heavily favors large holders. Quadratic voting
partially corrects this: a holder with 10,000 tokens gets `sqrt(10000) = 100`
votes instead of 10,000.

Add `VotingMode` enum: `TokenWeighted | Quadratic`. Store in governor config.

In `cast_vote()`, when mode is `Quadratic`:
```rust
let raw_power = vote_token.get_past_votes(voter, snapshot_ledger);
let effective_power = integer_sqrt(raw_power);
```

`integer_sqrt(n)` — implement using Newton's method for `u128`.
This must not use `f64` (no floats in WASM contracts).

**Important:** quorum is always computed against raw token supply
(not quadratic-adjusted) to prevent quorum being unreachable when
all voters use their quadratic-dampened power. Document this explicitly.

Unit tests: verify known values (100 tokens → 10 votes, 10000 → 100,
1 → 1, 0 → 0, u128::MAX → correct floor sqrt).

---

**#8 — `[BUG]` Delegate chain resolves incorrectly when delegatee re-delegates after snapshot**

**Scenario:**
1. Account A delegates to B at ledger 100
2. Account B delegates to C at ledger 100
3. Proposal created with vote_start = 200 (snapshot at 199)
4. At ledger 150, B removes delegation (delegates to self)
5. At ledger 201, A casts a vote — which address gets credit?

Current behavior: `get_votes()` walks the *current* delegation chain at
vote time (ledger 201), finds A→self (since B changed), gives A's votes
to A. But A's checkpoint says A had X votes at ledger 199 with B as delegatee.

Expected behavior: voting power should be based on the snapshot state
at `vote_start - 1`. Delegation changes after snapshot should not affect
the current proposal.

This requires either: (a) snapshotting the full delegation graph at proposal
creation (expensive), or (b) reading delegation state at the snapshot ledger
via checkpoints on the delegation map too (requires adding checkpoints to
`delegation` contract).

**Decision needed in comments before implementation.** Both approaches are
valid — we need a maintainer decision on which to pursue.

---

**#9 — `[FEATURE]` Build `ProposalTimeline` — state machine stepper component**

A horizontal stepper at `frontend/src/components/ProposalTimeline/` that
visualizes where a proposal is in its lifecycle.

Steps to show: `Pending → Active → Succeeded/Defeated → Queued → Executed`
(with `Vetoed`, `Cancelled`, `Expired` as terminal error states shown in red).

For each step:
- Show ledger range (e.g. "Ledgers 2400–4800" under Active step)
- Show human-readable time estimate ("~2 days" based on average ledger time)
- Show vote counts under the Active step (for / against / abstain)
- Show ETA countdown under the Queued step

Current step highlighted. Completed steps checkmarked. Future steps greyed.
`Vetoed` / `Cancelled` / `Expired` replace the normal flow with a red terminal
state at the point of interruption.

No external stepper library. Tailwind + inline SVG for the connector lines.

---

**#10 — `[FEATURE]` `GET /proposals` indexer endpoint with multi-filter support**
```
GET /proposals?state=active,succeeded&proposer=G...&cursor=50&limit=20
```

Response per proposal:
```json
{
  "id": 42,
  "proposer": "G...",
  "state": "active",
  "for_votes": "450000000000",
  "against_votes": "120000000000",
  "abstain_votes": "30000000000",
  "quorum_needed": "500000000000",
  "quorum_met": false,
  "vote_start_ledger": 2400,
  "vote_end_ledger": 4800,
  "vote_end_estimated_at": "2026-03-24T10:00:00Z",
  "eta": null,
  "description_hash": "0xabc..."
}
```

`state` filter accepts a comma-separated list of `ProposalState` values.
Sorted by `vote_end_ledger DESC` by default.
`vote_end_estimated_at` is derived from `(vote_end_ledger - current_ledger) * 5s + now`.
Integration tests: filter by single state, multi-state, proposer, and combined.

---

**#11 — `[FEATURE]` `QuorumMeter` — live arc progress chart, no external chart libs**

A radial arc component at `frontend/src/components/QuorumMeter/`.

- Three arcs: For (green), Against (red), Abstain (grey) — stacked/adjacent
- A threshold line at the quorum % mark (e.g. at 40% of the arc)
- Center text: "X% of quorum" or "Quorum reached ✓"
- Animates as vote events arrive via WebSocket
- When quorum is met: the threshold line disappears, replaced by a checkmark
  animation (CSS transition only, no JS animation library)
- ARIA: `role="meter"`, `aria-valuenow`, `aria-valuemin="0"`, `aria-valuemax="100"`

SVG-based. All arc math in plain JS (no D3). Dimensions: 200×200px,
configurable via props.

---

**#12 — `[PERF]` `get_past_votes` scans linearly instead of binary-searching checkpoints**

The current implementation in `checkpoint.rs` uses:
```rust
checkpoints.iter().filter(|c| c.from_ledger <= target).last()
```

This is O(n) per vote cast. An active governance participant with 500
checkpoints (from 500 transfers) would make each vote 500× more expensive
than a new participant with 1 checkpoint.

Implement the binary search described in `checkpoint.rs::binary_search_checkpoint`.
The invariant: checkpoints are always appended in monotonically increasing
`from_ledger` order (guaranteed by only writing checkpoints on-chain where
ledger always increases). Standard binary search applies.

Add a benchmark test comparing instruction usage for a voter with 1, 10,
100, and 500 checkpoints. The O(log n) version should show sub-linear growth.

---

### `drips:high`

---

**#13 — `[FEATURE]` Predecessor-chained operations in `timelock_executor`**

Some governance actions must happen in sequence. Example: (1) upgrade contract
A to a new WASM hash, (2) call `initialize_v2()` on the upgraded contract A.
Step 2 cannot run before step 1 is complete.

`schedule(target, calldata, predecessor: Option<BytesN<32>>, salt, delay)`:
- `predecessor` is the `operation_id` of the operation that must be executed first
- If `predecessor` is `Some(id)` and `get_operation_state(id) != Done`,
  `execute()` must revert with `TimelockError::PredecessorNotExecuted`

`get_operation_state(id) -> OperationState`:
```rust
pub enum OperationState {
    Unset,    // never scheduled
    Waiting,  // scheduled but delay not elapsed
    Ready,    // delay elapsed, can execute
    Done,     // executed
}
```

Test: schedule op A (no predecessor) + op B (predecessor = A).
Assert B cannot execute before A. Execute A. Assert B now executable.
Assert B fails if called before A. All state transitions emit events.

---

**#14 — `[FEATURE]` Multi-target proposal execution with dynamic calldata dispatch**

`execute(proposal_id)` currently exists as a stub. Implement it:
```rust
for i in 0..proposal.targets.len() {
    let target = proposal.targets.get(i);
    let calldata = proposal.calldata.get(i);
    let value = proposal.values.get(i);
    // invoke target contract with calldata
    // forward `value` stroops of XLM if non-zero
}
```

The hard part: Soroban cross-contract calls require knowing the function name
and argument types at compile time. For governance execution, we need dynamic
dispatch. Implement `encode_calldata(fn_name: &str, args: Vec<ScVal>) -> Bytes`
and `decode_calldata(calldata: Bytes) -> (String, Vec<ScVal>)` using the
Soroban XDR encoding format.

Implement `execute()` to: (a) validate proposal is in `Queued` state,
(b) check `current_time >= eta`, (c) iterate targets and dispatch each call,
(d) if any call fails, revert the entire execution (all targets fail atomically),
(e) mark proposal as `Executed`, (f) emit `ProposalExecuted`.

Integration test: propose → vote → queue → execute a real cross-contract
call that changes state on a target contract → assert state changed.

---

**#15 — `[FEATURE]` Full state machine invariant tests with `proptest` — 50,000 cases**

In `tests/invariant/governor_invariants.rs`, use `proptest`'s state machine
strategy to generate random sequences of governance actions and assert that
the protocol invariants are never violated.

Actions to model: `propose`, `cast_vote` (for/against/abstain), `queue`,
`execute`, `cancel`, `veto`, `advance_ledger`.

Invariants that must hold under all action sequences:

1. A proposal can never transition to a state that precedes its current state
2. `Executed` is only reachable from `Queued` after `eta` has passed
3. `for_votes + against_votes + abstain_votes` always equals total unique voters × their power
4. No address can vote twice on the same proposal
5. `cancel()` only succeeds if called by proposer and proposal is `Pending` or `Active`
6. `veto()` only succeeds if proposal is `Queued` and within `veto_window`
7. `execute()` on an `Executed` proposal always fails
8. A proposal's vote counts never decrease

Run with `PROPTEST_CASES=50000` in CI. This is the regression test
that makes future refactors safe.

---

## Project Structure
```
soroban-governance/
├── contracts/
│   ├── governor/src/
│   │   ├── lib.rs
│   │   ├── proposal.rs
│   │   ├── vote.rs
│   │   ├── quorum.rs
│   │   ├── errors.rs
│   │   ├── events.rs
│   │   └── types.rs
│   ├── timelock_executor/src/lib.rs
│   ├── vote_token/src/
│   │   ├── lib.rs
│   │   └── checkpoint.rs
│   ├── delegation/src/
│   │   ├── lib.rs
│   │   └── tree.rs
│   └── veto_guardian/src/lib.rs
├── frontend/src/components/
│   ├── ProposalList/
│   ├── VoteModal/
│   ├── DelegatePanel/
│   ├── ProposalTimeline/
│   └── QuorumMeter/
├── indexer/src/
│   ├── handlers/
│   ├── db/
│   └── api/
└── tests/
    ├── unit/
    ├── invariant/
    └── integration/
```

## License
Apache-2.0