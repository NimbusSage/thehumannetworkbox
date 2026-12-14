# Keeping NetworkBox close to upstream

NetworkBox is a deep fork of The Human Network Box. Upstream still fixes real bugs
and adds art and systems we want, but our changes touch the same hot files
(sim tick, frame serialisation, web panels). The goal is to take upstream
work without ever letting it damage the fork.

## Layout

- `origin` is our fork (`NimbusSage/thehumannetworkbox`).
- `upstream` is the original project. Add it once:
  `git remote add upstream https://github.com/1homsi/thehumanbox.git`.
- `main` is ours and only ever moves by our own reviewed commits.
- `upstream-sync` is a scratch branch that mirrors upstream.

## Golden rules

1. **Never merge upstream into `main` directly.** One bad merge can bury a
   slice under hundreds of upstream files.
2. **Take upstream in slices, not in bulk.** Fetch, read the log, and pick the
   commits or PRs we actually want.
3. **Every sync is its own commit (or small stack) with tests.** Our slice
   stack is the reason a bad sync is easy to drop: `git reset --hard` to the
   last good slice.
4. **The fork owns its own namespaces.** New code lives in
   `crates/sim-core/src/sim/network/`, `apps/server/src/room.rs`,
   `apps/web/src/ui/panels/NetworkCommandPanel.tsx`, `apps/web/src/game/render/FogOverlay.tsx`,
   `apps/web/src/game/render/SatelliteMarkers.tsx`, and
   `apps/web/src/simulation/room.ts`. Upstream rarely touches these, so they
   merge cleanly.
5. **Theme every new era in the same sync.** When upstream adds an era,
   give it a networking / human-communications name right away (a light
   touch is best: add a word or change part of the name) and add it to
   `era-words.ts` and every locale's `words.era.themed`. Leaving one
   un-themed splits the UI between two naming styles.
6. **Keep upstream-file edits small and marked.** When we must change an
   upstream file (frame serialisation, command registry, era names), keep it
   to a few lines with a `// NetworkBox:` comment, so a conflict is trivial
   to resolve by hand.

## The routine

```bash
git fetch upstream
git log --oneline main..upstream/main      # what is new
git checkout -b upstream-sync upstream/main
```

Then, for each commit or PR worth having:

```bash
git checkout main
git cherry-pick -x <sha>                   # -x records the upstream sha
# fix conflicts in favour of the fork, keep upstream's intent
cargo test -p sim-core -p simulation-rs
cd apps/web && npx tsc --noEmit && npx vitest run
```

Commit the result as `sync(upstream): <what> (<sha>)`.

If a batch of upstream work is large and mostly independent of the fork
(art, new animals, a UI panel we do not touch), a merge of an upstream tag
into a dedicated branch is fine:

```bash
git checkout -b sync-2026-xx upstream/main
git merge main                            # resolve once, on the sync branch
# run the full suite, then squash-merge into main as one reviewable commit
```

## What protects us

- The Rust suites (`cargo test -p sim-core`, `cargo test -p simulation-rs`)
  and the web suite (`vitest`) are the contract. A sync that fails them does
  not land.
- Both wasm builds (`scripts/build-wasm.sh`, `scripts/build-wasm-threads.sh`)
  must pass after any `sim-core` sync.
- The slice log in `docs/NETWORKBOX.md` names what each fork commit did, so a
  dropped feature is visible in review.

## What to avoid

- No `git pull` on `main`, no merge commits of upstream into `main`.
- No rebasing `main` once it is shared: rebase only local sync branches.
- No upstream rename of a shared enum (`Era`, `CompanyKind`) without updating
  the fork's mappings in the same commit (`era-words.ts` is the classic
  example: the sim renamed eras and the web words drifted).
- No silent conflict resolution: if upstream and the fork disagree about a
  rule, the fork wins and the reason goes in the commit message.
