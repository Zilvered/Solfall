# Solfall workspace

Read [README.md](README.md) and [planning/README.md](planning/README.md) first. The standalone Bevy prototype is in active development. Follow the owner's requested milestone. For planning-only requests, keep the work to planning. Consult [decisions](planning/decisions.md) and the relevant design volumes for gameplay changes.

## Pull requests

- Fetch the latest `origin/main` before starting work. Create a short-lived branch for one change, such as `feat/machine-placement` or `fix/camera-jitter`. Keep unrelated work on separate branches.
- Review the diff against the target branch and run the relevant checks below. Push the working branch and open a pull request into `main`. Keep `main` for merged work.
- Explain the player or developer impact, list the checks actually run and call out remaining risks. Include steps for any hands-on tests. Use a draft for incomplete work.
- Address review feedback on the same branch and rerun affected checks. Leave the pull request open for the owner to merge unless they ask you to merge it. After merge, update local `main` by fast-forward.

## Standing code review requirement

The owner requires a dedicated reviewer for every change to game code, tests, build tools or recording scripts. Keep this role across milestones and sessions. Reuse the reviewer in the current session or start a fresh `solfall_reviewer` using [the project agent](.codex/agents/solfall_reviewer.toml). If a client lacks named agents, give an independent reviewer the instructions from that file. The reviewer never starts a second reviewer.

1. The lead coordinates implementation and sends the reviewer the base revision, changes and intended behavior. Review the entire change including new files and unstaged edits. Never overlap edits to one file.
2. The reviewer identifies issues and owns agreed cleanup. The lead inspects reviewer edits, resolves behavior issues and runs the relevant checks. Treat timing on this PC as a local observation.
3. Return the final diff and evidence to the reviewer before handoff, commit or release. Resolve material issues and repeat affected tests. Report outstanding risks. If independent review is unavailable, keep the change marked as awaiting review and explain the gap.

Run these checks for Rust changes.

```powershell
cargo fmt --check
cargo clippy --locked --profile prototype --all-targets --no-deps -- -D warnings
cargo test --locked --profile prototype
cargo build --locked --profile prototype
```

## Game tests and visible demos

- Keep routine automated runs hidden. Use low graphics by default and check other settings when they affect the result. Test gameplay in the running game through Bevy MCP with virtual input. Record the build, actions and observed results in the PR. Flag any missing coverage.
- Tell the lead when a major playable feature, substantial visual change or important visible bug is ready to show. Include the build and how to reach the scene. Pass this guidance to new and returning agents.
- The leads coordinate one brief, visible game window per milestone. Tell the owner what to watch for before opening it. Keep the mouse free and never send desktop input. If the game cannot show the scene that way, share a reviewed game-only capture and explain why.

## Keep documentation current

- Keep launch instructions and controls in [README.md](README.md), milestone status in [planning/README.md](planning/README.md) and approved design choices in [decisions](planning/decisions.md). Link to the relevant section instead of copying it.
- Verify current behavior against the source and tests. Keep milestone results on the relevant test card and per-change evidence in the PR. Use Git history for past changes. Do not recreate standalone architecture, testing or changelog documents unless the owner asks.
- Before opening a PR, search for references to changed commands, controls and paths. Update affected guidance in the same PR, remove stale claims and verify local links.

## Repository care

Keep each commit focused and buildable. Review the staged paths. Update relevant tests when behavior changes. Keep credentials, personal saves, local builds and captures out of Git. Review any requested progress video before sharing it privately.
