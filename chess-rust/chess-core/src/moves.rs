//! Moves and their classification.

use std::fmt;

use crate::castling::CastleSide;
use crate::piece::PieceKind;
use crate::square::Square;

/// What kind of move is being made.
///
/// The kind captures everything [`crate::position::Position::make`] needs to
/// know *besides* the two endpoints: whether something is captured, whether a
/// rook or an en-passant pawn has to be moved as a side effect, and what a
/// promoting pawn turns into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveKind {
    /// A move to an empty square with no side effects.
    Quiet,
    /// A capture of the piece standing on the destination square.
    Capture,
    /// A pawn's initial two-square advance, which may enable en passant.
    DoublePawnPush,
    /// An en passant capture: the captured pawn is *not* on the destination
    /// square but directly beside the capturing pawn.
    EnPassant,
    /// Castling; the king moves two squares and the rook jumps over it.
    Castle(CastleSide),
    /// A pawn reaching the last rank and turning into `promotes_to`
    /// (knight, bishop, rook, or queen), possibly capturing as it does.
    Promotion {
        /// The kind the pawn promotes to.
        promotes_to: PieceKind,
        /// Whether the promotion is also a capture.
        capture: bool,
    },
}

/// A single chess move.
///
/// Moves only make sense relative to the position they were generated from;
/// applying a move to any other position is a logic error. The fields are
/// public so clients can pattern-match and destructure a move; constructing
/// one by hand, however, bypasses all validation, so moves should come from
/// [`crate::position::Position::legal_moves`] or the parsing helpers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Move {
    /// The square the moving piece starts on.
    pub from: Square,
    /// The square the moving piece lands on. For castling this is the king's
    /// destination; for en passant it is the diagonal square behind the
    /// captured pawn.
    pub to: Square,
    /// What kind of move this is.
    pub kind: MoveKind,
}

impl Move {
    /// Whether this move captures a piece.
    pub const fn is_capture(self) -> bool {
        matches!(
            self.kind,
            MoveKind::Capture | MoveKind::EnPassant | MoveKind::Promotion { capture: true, .. }
        )
    }

    /// The piece kind a promoting pawn turns into, if this is a promotion.
    pub const fn promotion(self) -> Option<PieceKind> {
        match self.kind {
            MoveKind::Promotion { promotes_to, .. } => Some(promotes_to),
            _ => None,
        }
    }
}

impl fmt::Display for Move {
    /// Formats the move in UCI ("pure coordinate") notation: source square,
    /// destination square, and a lowercase promotion letter if any —
    /// `e2e4`, `e7e8q`. Castling is the king's two-square move, e.g. `e1g1`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.from, self.to)?;
        if let Some(piece) = self.promotion() {
            write!(f, "{}", piece.letter().to_ascii_lowercase())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uci_formatting() {
        let quiet = Move {
            from: Square::E2,
            to: Square::E4,
            kind: MoveKind::DoublePawnPush,
        };
        assert_eq!(quiet.to_string(), "e2e4");

        let promotion = Move {
            from: Square::E7,
            to: Square::E8,
            kind: MoveKind::Promotion {
                promotes_to: PieceKind::Queen,
                capture: false,
            },
        };
        assert_eq!(promotion.to_string(), "e7e8q");
    }

    #[test]
    fn capture_classification() {
        let en_passant = Move {
            from: Square::E5,
            to: Square::D6,
            kind: MoveKind::EnPassant,
        };
        assert!(en_passant.is_capture());

        let castle = Move {
            from: Square::E1,
            to: Square::G1,
            kind: MoveKind::Castle(CastleSide::Kingside),
        };
        assert!(!castle.is_capture());
    }
}
