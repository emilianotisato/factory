# Human QA Guide — PRD-034

Budget: **~2 minutes**. One check, after the merge and `factory upgrade`.

- [ ] **Real-data scar look (FR-1 to FR-3), ~2 min:**
  1. Run `factory learn --all-repos`.
  2. The scar block opens with `scars from each repo's last 10 features`.
  3. No scar cites cody-agent's October runs (`026-20261015-…`, `028-20261015-…`) or prokeycloud's `016-20261020-…`.
  4. The `Silent rubber-stamping on decide entries — 213/230` scar for factory is gone.
  5. Whatever remains looks current. A pack scar on recent prokeycloud features may stay; that one is real.
