//! Perft: the standard correctness test for move generation.
//!
//! `perft(position, depth)` counts the leaf nodes of the full legal move
//! tree. The counts for well-known positions are published (see the Chess
//! Programming Wiki's "Perft Results"), and matching them at several depths
//! makes it extraordinarily unlikely that any rule — castling through check,
//! en passant discoveries, promotion, pins — is implemented wrong, because
//! each known position is chosen to exercise those edge cases in bulk.
//!
//! The integration tests in `tests/perft.rs` run the standard suite.

use crate::moves::Move;
use crate::position::Position;

/// Counts the leaf nodes of the legal move tree rooted at `position`.
pub fn perft(position: &Position, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let moves = position.legal_moves();
    if depth == 1 {
        // The children *are* the leaves; counting them without making each
        // move roughly halves the total work ("bulk counting").
        return moves.len() as u64;
    }
    moves
        .iter()
        .map(|&mv| perft(&position.make(mv), depth - 1))
        .sum()
}

/// Perft split by first move: how many leaves each legal move leads to.
///
/// The classic debugging tool — compare against a trusted engine's output
/// (e.g. Stockfish's `go perft`) and descend into the move whose count
/// disagrees until the culprit position is small enough to eyeball.
pub fn perft_divide(position: &Position, depth: u32) -> Vec<(Move, u64)> {
    position
        .legal_moves()
        .into_iter()
        .map(|mv| (mv, perft(&position.make(mv), depth.saturating_sub(1))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shallow_perft_from_the_start() {
        let start = Position::start();
        assert_eq!(perft(&start, 0), 1);
        assert_eq!(perft(&start, 1), 20);
        assert_eq!(perft(&start, 2), 400);
        assert_eq!(perft(&start, 3), 8_902);
    }

    #[test]
    fn divide_sums_to_perft() {
        let start = Position::start();
        let total: u64 = perft_divide(&start, 3).iter().map(|(_, n)| n).sum();
        assert_eq!(total, perft(&start, 3));
    }
}
