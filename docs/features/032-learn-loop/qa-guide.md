# Human QA Guide — PRD-032

Budget: **~5 minutes**. One check only — the only row in `prd.md` §10 that requires human judgment (signal quality and anti-fatigue feel against your real operational history).

- [ ] **Real-data reflection pass (`FR-4`, `FR-6`) — ~5 min (most important):**
  1. After installing the branch build (or running `cargo run --`), run `factory learn --all-repos` against your live `~/.local/share/factory/factory.db` (it syncs your 15 repos and repairs the 13 historical Cursor `CompletedAtMs` runs without touching Claude `sub_*` columns).
  2. Check that at most 3 ranked scars surface by default, every scar cites real run IDs / repos (e.g. `testguard` false positives, `cody-agent` gate reds, `prokeycloud` `gate_transcript` bloat), and `factory learn --all` shows the full ranked list cleanly.
  3. Run one attended `/reflect` session and confirm: it stays scarce (no generic "Staff Engineer" advice), enforces the 4-tier fix hierarchy (guardrail → config → refactor idea → prose dead last), separates Scope A / B / C cleanly, and feels valuable rather than fatiguing.
