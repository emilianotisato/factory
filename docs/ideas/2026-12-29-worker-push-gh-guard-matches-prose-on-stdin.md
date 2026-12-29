---
title: "Worker push/gh guard matches prose on stdin"
state: "open"
added: "2026-12-29"
origin: "harvest 2026-12-29"
---

**Seen in PRD-039.** The worker hook's push/`gh` guard blocked `factory docs log add … --body-file -` because the heredoc body said "commit and push". The worker worked around it by writing bodies to files.

**Want.** The guard matches command words (argv after shell parsing), not text inside a heredoc or a quoted argument. A regression case pins `cat <<EOF | factory docs log add … --body-file -` with "git push" in the body as allowed.
