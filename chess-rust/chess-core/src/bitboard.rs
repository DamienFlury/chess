//! The [`Bitboard`]: a set of squares packed into a single 64-bit integer.
//!
//! Bit *n* corresponds to the square with LERF index *n* (see
//! [`crate::square`]), so bit 0 is `a1` and bit 63 is `h8`. Every piece type
//! of every colour gets its own bitboard in [`crate::position::Position`],
//! and all set operations — union, intersection, complement — become single
//! CPU instructions.
//!
//! Two idioms appear throughout the engine and are worth internalising:
//!
//! * **Membership as intersection**: "is there a knight on a square attacked
//!   from `sq`?" is `knight_attacks(sq) & knights != EMPTY`.
//! * **Iteration by popping the lowest bit**: `for square in bitboard { … }`
//!   repeatedly extracts the least-significant set bit, visiting each square
//!   exactly once.

use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};

use crate::square::{File, Rank, Square};

/// A set of squares, one bit per square (bit 0 = `a1`, bit 63 = `h8`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Bitboard(u64);

impl Bitboard {
    /// The empty set.
    pub const EMPTY: Bitboard = Bitboard(0);

    /// The set of all 64 squares.
    pub const FULL: Bitboard = Bitboard(u64::MAX);

    /// The 32 light squares (`h1` is light).
    pub const LIGHT_SQUARES: Bitboard = Bitboard(0x55AA_55AA_55AA_55AA);

    /// The 32 dark squares (`a1` is dark).
    pub const DARK_SQUARES: Bitboard = Bitboard(0xAA55_AA55_AA55_AA55);

    /// A bitboard from raw bits. Bit *n* is the square with index *n*.
    pub const fn from_bits(bits: u64) -> Bitboard {
        Bitboard(bits)
    }

    /// The raw bits of this bitboard.
    pub const fn bits(self) -> u64 {
        self.0
    }

    /// The set containing only `square`.
    pub const fn from_square(square: Square) -> Bitboard {
        Bitboard(1 << square.index())
    }

    /// All squares on `file`.
    pub const fn file(file: File) -> Bitboard {
        Bitboard(0x0101_0101_0101_0101 << file.index())
    }

    /// All squares on `rank`.
    pub const fn rank(rank: Rank) -> Bitboard {
        Bitboard(0xFF << (8 * rank.index()))
    }

    /// Whether `square` is in the set.
    pub const fn contains(self, square: Square) -> bool {
        self.0 & Bitboard::from_square(square).0 != 0
    }

    /// Adds `square` to the set.
    pub fn insert(&mut self, square: Square) {
        self.0 |= Bitboard::from_square(square).0;
    }

    /// Removes `square` from the set.
    pub fn remove(&mut self, square: Square) {
        self.0 &= !Bitboard::from_square(square).0;
    }

    /// Whether the set is empty.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The number of squares in the set.
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// The square with the lowest index in the set, if any.
    ///
    /// For the ray attacks in [`crate::attacks`] this is the *first* square
    /// along a ray pointing towards `h8` (north, east, north-east, north-west).
    pub const fn first(self) -> Option<Square> {
        if self.is_empty() {
            None
        } else {
            Some(Square::from_index(self.0.trailing_zeros() as usize))
        }
    }

    /// The square with the highest index in the set, if any.
    ///
    /// This is the first square along a ray pointing towards `a1` (south,
    /// west, south-east, south-west).
    pub const fn last(self) -> Option<Square> {
        if self.is_empty() {
            None
        } else {
            Some(Square::from_index(63 - self.0.leading_zeros() as usize))
        }
    }

    /// Removes the square with the lowest index from the set and returns it.
    ///
    /// `bits & (bits - 1)` clears exactly the least-significant set bit.
    pub fn pop_first(&mut self) -> Option<Square> {
        let square = self.first()?;
        self.0 &= self.0 - 1;
        Some(square)
    }
}

impl BitAnd for Bitboard {
    type Output = Bitboard;

    fn bitand(self, rhs: Bitboard) -> Bitboard {
        Bitboard(self.0 & rhs.0)
    }
}

impl BitOr for Bitboard {
    type Output = Bitboard;

    fn bitor(self, rhs: Bitboard) -> Bitboard {
        Bitboard(self.0 | rhs.0)
    }
}

impl BitXor for Bitboard {
    type Output = Bitboard;

    fn bitxor(self, rhs: Bitboard) -> Bitboard {
        Bitboard(self.0 ^ rhs.0)
    }
}

impl Not for Bitboard {
    type Output = Bitboard;

    fn not(self) -> Bitboard {
        Bitboard(!self.0)
    }
}

impl BitAndAssign for Bitboard {
    fn bitand_assign(&mut self, rhs: Bitboard) {
        self.0 &= rhs.0;
    }
}

impl BitOrAssign for Bitboard {
    fn bitor_assign(&mut self, rhs: Bitboard) {
        self.0 |= rhs.0;
    }
}

impl BitXorAssign for Bitboard {
    fn bitxor_assign(&mut self, rhs: Bitboard) {
        self.0 ^= rhs.0;
    }
}

impl IntoIterator for Bitboard {
    type Item = Square;
    type IntoIter = Squares;

    fn into_iter(self) -> Squares {
        Squares(self)
    }
}

/// Iterator over the squares of a [`Bitboard`], in ascending index order.
///
/// Each step pops the lowest square via [`Bitboard::pop_first`].
pub struct Squares(Bitboard);

impl Iterator for Squares {
    type Item = Square;

    fn next(&mut self) -> Option<Square> {
        self.0.pop_first()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let count = self.0.count() as usize;
        (count, Some(count))
    }
}

impl ExactSizeIterator for Squares {}

impl fmt::Debug for Bitboard {
    /// Renders the board as an 8×8 grid with rank 8 on top, which is far
    /// easier to check at a glance than a hexadecimal number.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Bitboard({:#018x})", self.0)?;
        for rank in Rank::ALL.iter().rev() {
            for file in File::ALL {
                let mark = if self.contains(Square::new(file, *rank)) {
                    "X "
                } else {
                    ". "
                };
                f.write_str(mark)?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_remove_contains() {
        let mut board = Bitboard::EMPTY;
        board.insert(Square::E4);
        board.insert(Square::A1);
        assert!(board.contains(Square::E4));
        assert!(!board.contains(Square::E5));
        board.remove(Square::E4);
        assert!(!board.contains(Square::E4));
        assert_eq!(board, Bitboard::from_square(Square::A1));
    }

    #[test]
    fn iteration_visits_squares_in_ascending_order() {
        let board = Bitboard::from_square(Square::C3)
            | Bitboard::from_square(Square::A1)
            | Bitboard::from_square(Square::H8);
        let squares: Vec<Square> = board.into_iter().collect();
        assert_eq!(squares, vec![Square::A1, Square::C3, Square::H8]);
    }

    #[test]
    fn files_and_ranks_have_eight_squares() {
        assert_eq!(Bitboard::file(File::D).count(), 8);
        assert_eq!(Bitboard::rank(Rank::R5).count(), 8);
        assert!(Bitboard::file(File::D).contains(Square::D7));
        assert!(Bitboard::rank(Rank::R5).contains(Square::D5));
    }

    #[test]
    fn first_and_last() {
        let board = Bitboard::from_square(Square::B2) | Bitboard::from_square(Square::G7);
        assert_eq!(board.first(), Some(Square::B2));
        assert_eq!(board.last(), Some(Square::G7));
        assert_eq!(Bitboard::EMPTY.first(), None);
    }

    #[test]
    fn pop_first_removes_squares_in_ascending_order() {
        let mut board = Bitboard::from_square(Square::C3)
            | Bitboard::from_square(Square::A1)
            | Bitboard::from_square(Square::H8);
        assert_eq!(board.pop_first(), Some(Square::A1));
        assert_eq!(board.pop_first(), Some(Square::C3));
        assert_eq!(board.pop_first(), Some(Square::H8));
        assert_eq!(board.pop_first(), None);
    }

    #[test]
    fn light_squares_bitboard_agrees_with_is_light() {
        for square in Square::all() {
            assert_eq!(Bitboard::LIGHT_SQUARES.contains(square), square.is_light());
        }
    }

    #[test]
    fn light_and_dark_squares_partition_the_board() {
        assert_eq!(
            Bitboard::LIGHT_SQUARES | Bitboard::DARK_SQUARES,
            Bitboard::FULL
        );
        assert_eq!(
            Bitboard::LIGHT_SQUARES & Bitboard::DARK_SQUARES,
            Bitboard::EMPTY
        );
        assert!(Bitboard::DARK_SQUARES.contains(Square::A1));
        assert!(Bitboard::LIGHT_SQUARES.contains(Square::H1));
    }
}
