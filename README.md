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

