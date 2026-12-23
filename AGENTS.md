# Agent Guide

For AI agents, and for people who work with them. The rules for the code, the tests and the commits are in
[CONTRIBUTING.md](CONTRIBUTING.md); they apply to everyone.

**If `local/AGENTS.md` exists, read it completely before anything else.** It holds the rules of the computer you are on (its
memory, its sound, folders that must not be touched, who pushes) and goes before this file. Git ignores it.

- [docs/plan.md](docs/plan.md) is the working diary: what was built, in which order, and why.
- The app on this computer may be somebody's own, in use right now. Do not start, stop or reinstall it, and do not use its data
  folder or its port 4747 for a test: `--data-dir <folder>` and another port.
- Heavy jobs (builds, browser tests, model runs) go through `tools/heavy.sh`, sound in tests through `tools/own-sound.sh`.
- Several agents may share one checkout: commit only your own paths (`git commit -m "<message>" -- <paths>`), in small steps.
  No `git add -A`, `git stash`, `git reset`, `git checkout <path>`, `git clean` or rebase.
- Never commit audio, video, models, song texts, covers or anybody's data.
- Report plainly what was tested, and what could not be.
