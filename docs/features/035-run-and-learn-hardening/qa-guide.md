# Human QA Guide — PRD-035

Budget: **~2 minutes**. One check, after the merge and `factory upgrade --edge` (or `factory upgrade`).

- [ ] **Live-store sync & reclassification look (FR-2 to FR-3), ~2 min:**
  1. Run `factory learn --all-repos`.
  2. The 12 `learn sync: ... retro: sqlite: UNIQUE constraint failed: retro_steps.repo, retro_steps.feature, retro_steps.step` stderr errors are gone.
  3. Run `factory learn --all-repos --no-sync --json` and confirm `gate_red_rate:factory:class:other` is gone or greatly reduced, and any remaining cross-repo `gate_red_rate:factory:class:*` scar carries non-empty `evidence_refs`.
