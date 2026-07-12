//! Castling sides and castling rights.

use std::fmt;

use crate::piece::Color;
use crate::square::{File, Square};

/// The two wings a king may castle to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CastleSide {
    /// Castling towards the h-file (`O-O`).
    Kingside,
    /// Castling towards the a-file (`O-O-O`).
    Queenside,
}

impl CastleSide {
    /// Both sides.
    pub const ALL: [CastleSide; 2] = [CastleSide::Kingside, CastleSide::Queenside];

    /// This side's index: kingside is 0, queenside is 1.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The file the king lands on: `g` kingside, `c` queenside.
    pub const fn king_target_file(self) -> File {
        match self {
            CastleSide::Kingside => File::G,
            CastleSide::Queenside => File::C,
        }
    }

    /// The file the castling rook starts on: `h` kingside, `a` queenside.
    pub const fn rook_file(self) -> File {
        match self {
            CastleSide::Kingside => File::H,
            CastleSide::Queenside => File::A,
        }
    }

    /// The file the castling rook lands on: `f` kingside, `d` queenside.
    pub const fn rook_target_file(self) -> File {
        match self {
            CastleSide::Kingside => File::F,
            CastleSide::Queenside => File::D,
        }
    }
}

/// The set of castling moves that are still available to the two players.
///
/// A right is lost forever once the king moves, the corresponding rook moves,
/// or the corresponding rook is captured — even if the pieces later return to
/// their starting squares. Whether castling is *currently playable* (squares
/// empty, king not passing through check) is a separate question answered by
/// move generation.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CastlingRights(u8);

impl CastlingRights {
    /// No castling available to either player.
    pub const NONE: CastlingRights = CastlingRights(0);

    /// All four castling moves available (the starting position).
    pub const ALL: CastlingRights = CastlingRights(0b1111);

    /// The bit representing one colour's right on one side.
    const fn flag(color: Color, side: CastleSide) -> u8 {
        1 << (2 * color.index() + side.index())
    }

    /// Whether `color` may still castle on `side`.
    pub const fn allows(self, color: Color, side: CastleSide) -> bool {
        self.0 & CastlingRights::flag(color, side) != 0
    }

    /// Adds `color`'s right to castle on `side`.
    pub fn grant(&mut self, color: Color, side: CastleSide) {
        self.0 |= CastlingRights::flag(color, side);
    }

    /// Permanently removes `color`'s right to castle on `side`.
    pub fn revoke(&mut self, color: Color, side: CastleSide) {
        self.0 &= !CastlingRights::flag(color, side);
    }

    /// Removes every right that depends on the piece standing on `square`.
    ///
    /// Called for both endpoints of every move: moving a king or rook off its
    /// home square loses the right, and so does capturing a rook *on* its
    /// home square (the `to` endpoint). Squares that carry no rights are
    /// simply ignored, so callers need no special cases.
    pub fn revoke_for_square(&mut self, square: Square) {
        match square {
            Square::E1 => {
                self.revoke(Color::White, CastleSide::Kingside);
                self.revoke(Color::White, CastleSide::Queenside);
            }
            Square::H1 => self.revoke(Color::White, CastleSide::Kingside),
            Square::A1 => self.revoke(Color::White, CastleSide::Queenside),
            Square::E8 => {
                self.revoke(Color::Black, CastleSide::Kingside);
                self.revoke(Color::Black, CastleSide::Queenside);
            }
            Square::H8 => self.revoke(Color::Black, CastleSide::Kingside),
            Square::A8 => self.revoke(Color::Black, CastleSide::Queenside),
            _ => {}
        }
    }
}

impl fmt::Debug for CastlingRights {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CastlingRights(")?;
        let mut any = false;
        for (color, side, letter) in [
            (Color::White, CastleSide::Kingside, 'K'),
            (Color::White, CastleSide::Queenside, 'Q'),
            (Color::Black, CastleSide::Kingside, 'k'),
            (Color::Black, CastleSide::Queenside, 'q'),
        ] {
            if self.allows(color, side) {
                write!(f, "{letter}")?;
                any = true;
            }
        }
        if !any {
            write!(f, "-")?;
        }
        write!(f, ")")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grant_and_revoke() {
        let mut rights = CastlingRights::NONE;
        rights.grant(Color::White, CastleSide::Kingside);
        assert!(rights.allows(Color::White, CastleSide::Kingside));
        assert!(!rights.allows(Color::White, CastleSide::Queenside));
        assert!(!rights.allows(Color::Black, CastleSide::Kingside));

        rights.revoke(Color::White, CastleSide::Kingside);
        assert_eq!(rights, CastlingRights::NONE);
    }

    #[test]
    fn king_square_revokes_both_sides() {
        let mut rights = CastlingRights::ALL;
        rights.revoke_for_square(Square::E1);
        assert!(!rights.allows(Color::White, CastleSide::Kingside));
        assert!(!rights.allows(Color::White, CastleSide::Queenside));
        assert!(rights.allows(Color::Black, CastleSide::Kingside));
        assert!(rights.allows(Color::Black, CastleSide::Queenside));
    }

    #[test]
    fn rook_square_revokes_one_side() {
        let mut rights = CastlingRights::ALL;
        rights.revoke_for_square(Square::A8);
        assert!(rights.allows(Color::Black, CastleSide::Kingside));
        assert!(!rights.allows(Color::Black, CastleSide::Queenside));
    }

    #[test]
    fn unrelated_squares_are_ignored() {
        let mut rights = CastlingRights::ALL;
        rights.revoke_for_square(Square::E4);
        assert_eq!(rights, CastlingRights::ALL);
    }
}
