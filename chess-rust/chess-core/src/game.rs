//! The [`Game`]: a sequence of positions with the whole-game rules applied.
//!
//! A [`crate::position::Position`] answers questions about a single moment;
//! a `Game` remembers how we got there, which is what the repetition rule
//! needs, and is the type user interfaces should hold on to.

use std::fmt;

use crate::bitboard::Bitboard;
use crate::fen::FenError;
use crate::moves::Move;
use crate::piece::{Color, PieceKind};
use crate::position::Position;

/// The state of a game: finished or not, and how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameStatus {
    /// The game continues; the side to move has at least one legal move.
    InProgress,
    /// The side to move is checkmated; `winner` delivered the mate.
    Checkmate {
        /// The side that won.
        winner: Color,
    },
    /// The game is drawn.
    Draw(DrawReason),
}

/// Why a game is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawReason {
    /// The side to move has no legal move but is not in check.
    Stalemate,
    /// Fifty full moves passed without a capture or pawn move.
    ///
    /// Under FIDE rules this draw must be *claimed* (only at seventy-five
    /// moves is it automatic); like most software, this engine applies it as
    /// soon as either player could claim it.
    FiftyMoveRule,
    /// The same position occurred three times with the same side to move,
    /// castling rights, and en passant possibilities. Also a claimable draw
    /// by the rules, applied automatically here.
    ThreefoldRepetition,
    /// Neither side has enough material to ever deliver checkmate
    /// (bare kings, a lone minor piece, or same-coloured bishops).
    InsufficientMaterial,
}

impl fmt::Display for DrawReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DrawReason::Stalemate => "stalemate",
            DrawReason::FiftyMoveRule => "the fifty-move rule",
            DrawReason::ThreefoldRepetition => "threefold repetition",
            DrawReason::InsufficientMaterial => "insufficient material",
        })
    }
}

/// Why a move could not be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayError {
    /// The move is not legal in the current position.
    IllegalMove,
    /// The game is already over.
    GameOver,
}

impl fmt::Display for PlayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PlayError::IllegalMove => "that move is not legal in this position",
            PlayError::GameOver => "the game is already over",
        })
    }
}

impl std::error::Error for PlayError {}

/// A chess game: a starting position and the moves played since.
///
/// The full position after every move is kept (positions are tiny), which
/// makes undo and repetition detection trivial.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    /// Every position so far; `positions[0]` is the start and
    /// `positions.last()` is current. Always one longer than `moves`.
    positions: Vec<Position>,
    /// The moves played, in order.
    moves: Vec<Move>,
}

impl Game {
    /// A new game from the standard starting position.
    pub fn new() -> Game {
        Game::from_position(Position::start())
    }

    /// A game starting from an arbitrary position.
    pub fn from_position(position: Position) -> Game {
        Game {
            positions: vec![position],
            moves: Vec::new(),
        }
    }

    /// A game starting from a position given in FEN.
    pub fn from_fen(fen: &str) -> Result<Game, FenError> {
        Ok(Game::from_position(Position::from_fen(fen)?))
    }

    /// The current position.
    pub fn position(&self) -> &Position {
        self.positions.last().expect("a game always has a position")
    }

    /// The moves played so far.
    pub fn moves(&self) -> &[Move] {
        &self.moves
    }

    /// The game so far as `(position before the move, move)` pairs — exactly
    /// what is needed to render a move list in SAN.
    pub fn history(&self) -> impl Iterator<Item = (&Position, Move)> {
        self.positions.iter().zip(self.moves.iter().copied())
    }

    /// Plays a move, which must be legal in the current position.
    pub fn play(&mut self, mv: Move) -> Result<(), PlayError> {
        if self.status() != GameStatus::InProgress {
            return Err(PlayError::GameOver);
        }
        if !self.position().legal_moves().contains(&mv) {
            return Err(PlayError::IllegalMove);
        }
        self.positions.push(self.position().make(mv));
        self.moves.push(mv);
        Ok(())
    }

    /// Takes back the last move, returning it, or `None` at the start.
    pub fn undo(&mut self) -> Option<Move> {
        let undone = self.moves.pop()?;
        self.positions.pop();
        Some(undone)
    }

    /// The status of the game: in progress, checkmate, or one of the draws.
    ///
    /// Checkmate and stalemate are checked before the counting rules, so a
    /// mate delivered on the move that fills the fifty-move clock still wins.
    pub fn status(&self) -> GameStatus {
        let position = self.position();

        if position.legal_moves().is_empty() {
            return if position.in_check() {
                GameStatus::Checkmate {
                    winner: position.side_to_move().opponent(),
                }
            } else {
                GameStatus::Draw(DrawReason::Stalemate)
            };
        }
        if position.halfmove_clock() >= 100 {
            return GameStatus::Draw(DrawReason::FiftyMoveRule);
        }
        if self.is_threefold_repetition() {
            return GameStatus::Draw(DrawReason::ThreefoldRepetition);
        }
        if self.is_insufficient_material() {
            return GameStatus::Draw(DrawReason::InsufficientMaterial);
        }
        GameStatus::InProgress
    }

    /// Whether the current position has now occurred at least three times.
    ///
    /// Only positions since the last irreversible move (a capture or pawn
    /// move) can possibly repeat, so the scan walks backwards at most
    /// `halfmove_clock` steps.
    fn is_threefold_repetition(&self) -> bool {
        let current = self.position();
        let key = current.repetition_key();
        let lookback = current.halfmove_clock() as usize;
        let occurrences = self
            .positions
            .iter()
            .rev()
            .take(lookback + 1)
            .filter(|position| position.repetition_key() == key)
            .count();
        occurrences >= 3
    }

    /// Whether checkmate has become impossible for both sides.
    ///
    /// True for the classic dead positions: king versus king, king and one
    /// minor piece versus king, and any number of bishops (either colour)
    /// that all stand on squares of one shade. Anything else — including two
    /// knights — can still construct a mate, however unlikely.
    fn is_insufficient_material(&self) -> bool {
        let position = self.position();
        for heavy in [PieceKind::Pawn, PieceKind::Rook, PieceKind::Queen] {
            for color in Color::ALL {
                if !position.pieces(color, heavy).is_empty() {
                    return false;
                }
            }
        }

        let knights = position.pieces(Color::White, PieceKind::Knight)
            | position.pieces(Color::Black, PieceKind::Knight);
        let bishops = position.pieces(Color::White, PieceKind::Bishop)
            | position.pieces(Color::Black, PieceKind::Bishop);

        match (knights.count(), bishops.count()) {
            // Bare kings, or one lone minor piece.
            (0, 0) | (1, 0) | (0, 1) => true,
            // Bishops only: a mate needs bishops on both square colours.
            (0, _) => {
                (bishops & Bitboard::LIGHT_SQUARES).is_empty()
                    || (bishops & Bitboard::DARK_SQUARES).is_empty()
            }
            _ => false,
        }
    }
}

impl Default for Game {
    fn default() -> Game {
        Game::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::MoveKind;
    use crate::square::Square;

    fn play_san(game: &mut Game, san: &str) {
        let mv = game
            .position()
            .parse_san(san)
            .unwrap_or_else(|| panic!("{san} should be legal"));
        game.play(mv).unwrap();
    }

    #[test]
    fn fools_mate_is_checkmate() {
        let mut game = Game::new();
        for san in ["f3", "e5", "g4", "Qh4"] {
            play_san(&mut game, san);
        }
        assert_eq!(
            game.status(),
            GameStatus::Checkmate {
                winner: Color::Black
            }
        );
        // No more moves are accepted …
        let any = game.position().legal_moves().first().copied();
        assert_eq!(any, None);
        // … and undo brings the game back to life.
        game.undo();
        assert_eq!(game.status(), GameStatus::InProgress);
    }

    #[test]
    fn stalemate_is_a_draw() {
        // Black to move has no legal moves and is not in check.
        let game = Game::from_fen("k7/8/1Q6/8/8/8/8/4K3 b - - 0 1").unwrap();
        assert_eq!(game.status(), GameStatus::Draw(DrawReason::Stalemate));
    }

    #[test]
    fn shuffling_knights_repeats_the_position() {
        let mut game = Game::new();
        // Ng1-f3-g1 twice over: the starting position occurs three times
        // (start, after move 4, after move 8).
        for san in ["Nf3", "Nf6", "Ng1", "Ng8", "Nf3", "Nf6", "Ng1", "Ng8"] {
            play_san(&mut game, san);
        }
        assert_eq!(
            game.status(),
            GameStatus::Draw(DrawReason::ThreefoldRepetition)
        );
    }

    #[test]
    fn castling_rights_distinguish_repetitions() {
        // A king shuffle returns the same piece placement, but the lost
        // castling rights make it a *different* position for repetition
        // purposes, so shuffling twice is not yet a threefold repetition.
        let mut game = Game::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
        for san in ["Ke2", "Ke7", "Ke1", "Ke8", "Ke2", "Ke7", "Ke1", "Ke8"] {
            play_san(&mut game, san);
        }
        assert_eq!(game.status(), GameStatus::InProgress);
    }

    #[test]
    fn bare_kings_are_a_draw() {
        let game = Game::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        assert_eq!(
            game.status(),
            GameStatus::Draw(DrawReason::InsufficientMaterial)
        );
    }

    #[test]
    fn same_coloured_bishops_cannot_mate() {
        // Both bishops live on dark squares.
        let game = Game::from_fen("4k3/8/8/2B5/8/4B3/8/4K3 w - - 0 1").unwrap();
        assert_eq!(
            game.status(),
            GameStatus::Draw(DrawReason::InsufficientMaterial)
        );
        // Opposite-coloured bishops can still (cooperatively) mate.
        let game = Game::from_fen("4k3/8/8/2B5/8/3B4/8/4K3 w - - 0 1").unwrap();
        assert_eq!(game.status(), GameStatus::InProgress);
    }

    #[test]
    fn the_fifty_move_rule_kicks_in_at_a_hundred_half_moves() {
        let game = Game::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 100 80").unwrap();
        assert_eq!(game.status(), GameStatus::Draw(DrawReason::FiftyMoveRule));
        let game = Game::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 99 80").unwrap();
        assert_eq!(game.status(), GameStatus::InProgress);
    }

    #[test]
    fn illegal_moves_are_rejected() {
        let mut game = Game::new();
        let illegal = Move {
            from: Square::E2,
            to: Square::E5,
            kind: MoveKind::Quiet,
        };
        assert_eq!(game.play(illegal), Err(PlayError::IllegalMove));
    }
}
