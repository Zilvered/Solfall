# Solfall workspace

Read [README.md](README.md) and [planning/README.md](planning/README.md) first. The standalone Bevy prototype is in active development. Follow the owner's requested milestone. For planning-only requests, keep the work to planning. Consult [decisions](planning/decisions.md) and the relevant design volumes for gameplay changes.

## Standing code review requirement

The owner requires a dedicated reviewer for every change to game code, tests, build tools or recording scripts. Keep this role across milestones and sessions. Reuse the reviewer in the current session or start a fresh `solfall_reviewer` using [the project agent](.codex/agents/solfall_reviewer.toml). If a client lacks named agents, give an independent reviewer the instructions from that file. The reviewer never starts a second reviewer.

1. The lead coordinates implementation and sends the reviewer the base revision, changes and intended behavior. Review the entire change including new files and unstaged edits. Never overlap edits to one file.
2. The reviewer identifies issues and owns agreed cleanup. The lead inspects reviewer edits, resolves behavior issues and runs the [checks](TESTING.md). Use hidden low-graphics runs with no desktop input for automated game tests. Treat timing on this PC as a local observation.
3. Return the final diff and evidence to the reviewer before handoff, commit or release. Resolve material issues and repeat affected tests. Report outstanding risks. If independent review is unavailable, keep the change marked as awaiting review and explain the gap.

## Repository care

Keep each commit focused and buildable. Review the staged paths and verify links. Update the relevant code map, tests or design decisions with behavior changes. Keep credentials, personal saves, local builds and captures out of Git. Review any requested progress video before sharing it privately.
