# chess-rust

A chess engine in Rust, written to be *read*. The goal of this workspace is a
textbook-clean reference implementation of the rules of chess — bitboards,
legal move generation, FEN, SAN, and every draw rule — with a terminal client
and a Dioxus UI on top. There is deliberately **no AI**: this is the rule
book, not a player.

```
chess-rust/
├── chess-core/   the rules engine (no dependencies)
├── chess-cli/    two-player chess in the terminal (just chess-core and std)
└── chess-ui/     point-and-click board in the browser or a window (Dioxus)
```

## Playing

Terminal:

```sh
cargo run -p chess-cli
```

Moves are accepted in algebraic notation (`e4`, `Nf3`, `O-O`, `exd5`, `e8=Q`)
or as coordinates (`e2e4`, `e7e8q`); `help` lists the commands (`moves`,
`undo`, `fen`, `history`, …).

UI (web, the default): install the [Dioxus CLI](https://dioxuslabs.com/learn/0.6/getting_started/)
once with `cargo install dioxus-cli`, then

```sh
cd chess-ui
dx serve --open
```

UI (native desktop window; needs the system WebView, e.g. WebKitGTK on Linux):

```sh
cargo run -p chess-ui --no-default-features --features desktop
```

## Design notes

The choices below optimise for clarity first and cite the "fast way" second —
useful if you're comparing your own engine against this one.

**Bitboards.** A [`Bitboard`] is a `u64` with one bit per square (`a1` = bit
0, `h8` = bit 63 — the standard little-endian rank-file mapping). The board
lives in eight of them: one per piece kind plus one per colour, so "white
rook on e1" means the `e1` bit is set in both the rook and the white boards.
Set algebra turns rules questions into single instructions: *is this square
attacked by a knight?* is `knight_attacks(sq) & knights != 0`.

**Attack generation.** Leaper attacks (pawn, knight, king) are compile-time
`const fn` lookup tables. Sliders use the *classical ray-scan*: precomputed
rays per direction, cut at the first blocker with a bit-scan and one XOR
(`attacks.rs` has a diagram). Search engines use magic bitboards here; for a
rules engine the classical approach is simpler and fast enough by orders of
magnitude.

**Copy-make.** `Position::make(mv)` returns a new 80-byte `Position` instead
of mutating and undoing. Every "what if" — legality filtering, SAN
disambiguation, check detection — becomes trivially correct because nothing
ever needs unwinding.

**Pseudo-legal + filter.** Move generation produces pseudo-legal moves, then
keeps the ones whose resulting position leaves the mover's king safe. Pins,
en passant discoveries, and king walks all fall out of that one rule; only
castling checks its (intermediate-square) legality up front.

**Whole-game rules live in `Game`.** A `Position` is a snapshot; `Game` keeps
the history and applies the rules that need it: threefold repetition (with
the FIDE subtleties — castling rights and *usable* en passant squares
distinguish "same" positions), the fifty-move rule, and insufficient
material. Checkmate outranks the counting rules, per FIDE.

**Correctness = perft.** The engine's acceptance test is
[perft](https://www.chessprogramming.org/Perft): counting the full legal move
tree of standard stress positions (Kiwipete and friends) and matching the
published node counts. `cargo test` runs the suite to ~4M nodes per position
in seconds; `cargo test -p chess-core -- --ignored` goes to 313M nodes.
If you write your own movegen, wire up perft before anything else — it
catches castling-through-check, en-passant-pin, and promotion bugs that
casual play never will.

**Errors.** Anything that can fail on user input (`FEN` parsing, playing a
move) returns a proper `Result` with a descriptive error enum; anything that
can only fail through a programmer mistake (`make` with a garbage move)
documents its contract and uses `debug_assert!`.

[`Bitboard`]: chess-core/src/bitboard.rs

## Testing

```sh
cargo test               # unit tests + fast perft suite + doctests
cargo test -- --ignored  # deep perft (~15s, 313M nodes)
cargo clippy --workspace --all-targets
```
