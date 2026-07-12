//! Files, ranks, and squares of the chessboard.
//!
//! Squares are numbered using the *little-endian rank-file* (LERF) mapping
//! that is standard for bitboard engines:
//!
//! ```text
//!   a1 = 0,  b1 = 1,  …  h1 = 7,
//!   a2 = 8,  b2 = 9,  …  h2 = 15,
//!   …
//!   a8 = 56, b8 = 57, …  h8 = 63.
//! ```
//!
//! With this mapping, adding 8 to a square index moves one rank up the board
//! and adding 1 moves one file to the right, which makes bitboard shifts
//! correspond to simple board directions (see [`crate::bitboard`]).

use std::fmt;

/// A vertical column of the board, `a` through `h` from White's left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum File {
    /// The a-file.
    A,
    /// The b-file.
    B,
    /// The c-file.
    C,
    /// The d-file.
    D,
    /// The e-file.
    E,
    /// The f-file.
    F,
    /// The g-file.
    G,
    /// The h-file.
    H,
}

impl File {
    /// All files, from `a` to `h`.
    pub const ALL: [File; 8] = [
        File::A,
        File::B,
        File::C,
        File::D,
        File::E,
        File::F,
        File::G,
        File::H,
    ];

    /// This file's index: `a` is 0, `h` is 7.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The file with the given index. Panics if `index >= 8`.
    pub const fn from_index(index: usize) -> File {
        assert!(index < 8);
        File::ALL[index]
    }

    /// The file's lowercase letter, as used in algebraic notation.
    pub const fn letter(self) -> char {
        (b'a' + self as u8) as char
    }

    /// Parses a lowercase file letter (`'a'` through `'h'`).
    pub fn from_letter(letter: char) -> Option<File> {
        match letter {
            'a'..='h' => Some(File::from_index(letter as usize - 'a' as usize)),
            _ => None,
        }
    }
}

/// A horizontal row of the board. `R1` is White's back rank, `R8` is Black's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Rank {
    /// Rank 1, White's back rank.
    R1,
    /// Rank 2, where White's pawns start.
    R2,
    /// Rank 3.
    R3,
    /// Rank 4.
    R4,
    /// Rank 5.
    R5,
    /// Rank 6.
    R6,
    /// Rank 7, where Black's pawns start.
    R7,
    /// Rank 8, Black's back rank.
    R8,
}

impl Rank {
    /// All ranks, from 1 to 8.
    pub const ALL: [Rank; 8] = [
        Rank::R1,
        Rank::R2,
        Rank::R3,
        Rank::R4,
        Rank::R5,
        Rank::R6,
        Rank::R7,
        Rank::R8,
    ];

    /// This rank's index: rank 1 is 0, rank 8 is 7.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The rank with the given index. Panics if `index >= 8`.
    pub const fn from_index(index: usize) -> Rank {
        assert!(index < 8);
        Rank::ALL[index]
    }

    /// The rank's digit, as used in algebraic notation.
    pub const fn digit(self) -> char {
        (b'1' + self as u8) as char
    }

    /// Parses a rank digit (`'1'` through `'8'`).
    pub fn from_digit(digit: char) -> Option<Rank> {
        match digit {
            '1'..='8' => Some(Rank::from_index(digit as usize - '1' as usize)),
            _ => None,
        }
    }
}

/// One of the 64 squares of the board.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Square(u8);

impl Square {
    /// The number of squares on the board.
    pub const COUNT: usize = 64;

    /// The square at the intersection of `file` and `rank`.
    pub const fn new(file: File, rank: Rank) -> Square {
        Square((rank.index() * 8 + file.index()) as u8)
    }

    /// The square with the given LERF index. Panics if `index >= 64`.
    pub const fn from_index(index: usize) -> Square {
        assert!(index < Square::COUNT);
        Square(index as u8)
    }

    /// This square's LERF index: `a1` is 0, `h8` is 63.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// The file this square is on.
    pub const fn file(self) -> File {
        File::from_index(self.index() % 8)
    }

    /// The rank this square is on.
    pub const fn rank(self) -> Rank {
        Rank::from_index(self.index() / 8)
    }

    /// The square reached by stepping `file_delta` files to the right and
    /// `rank_delta` ranks up (from White's point of view), or `None` if the
    /// step leaves the board.
    pub fn offset(self, file_delta: i8, rank_delta: i8) -> Option<Square> {
        let file = self.file().index() as i8 + file_delta;
        let rank = self.rank().index() as i8 + rank_delta;
        if (0..8).contains(&file) && (0..8).contains(&rank) {
            Some(Square::new(
                File::from_index(file as usize),
                Rank::from_index(rank as usize),
            ))
        } else {
            None
        }
    }

    /// Parses a square from its algebraic name, e.g. `"e4"`.
    pub fn from_name(name: &str) -> Option<Square> {
        let mut chars = name.chars();
        let file = File::from_letter(chars.next()?)?;
        let rank = Rank::from_digit(chars.next()?)?;
        if chars.next().is_some() {
            return None;
        }
        Some(Square::new(file, rank))
    }

    /// Iterates over all 64 squares in index order (`a1`, `b1`, …, `h8`).
    pub fn all() -> impl Iterator<Item = Square> {
        (0..Square::COUNT).map(Square::from_index)
    }

    /// Whether this is a light square (`h1` is light, `a1` is dark).
    pub const fn is_light(self) -> bool {
        (self.file().index() + self.rank().index()) % 2 == 1
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.file().letter(), self.rank().digit())
    }
}

impl fmt::Debug for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// Defines a named constant for every square, e.g. `Square::E4`.
macro_rules! square_constants {
    ($($name:ident = $index:expr),* $(,)?) => {
        impl Square {
            $(
                #[doc = concat!("The ", stringify!($name), " square.")]
                pub const $name: Square = Square($index);
            )*
        }
    };
}

#[rustfmt::skip]
square_constants! {
    A1 = 0,  B1 = 1,  C1 = 2,  D1 = 3,  E1 = 4,  F1 = 5,  G1 = 6,  H1 = 7,
    A2 = 8,  B2 = 9,  C2 = 10, D2 = 11, E2 = 12, F2 = 13, G2 = 14, H2 = 15,
    A3 = 16, B3 = 17, C3 = 18, D3 = 19, E3 = 20, F3 = 21, G3 = 22, H3 = 23,
    A4 = 24, B4 = 25, C4 = 26, D4 = 27, E4 = 28, F4 = 29, G4 = 30, H4 = 31,
    A5 = 32, B5 = 33, C5 = 34, D5 = 35, E5 = 36, F5 = 37, G5 = 38, H5 = 39,
    A6 = 40, B6 = 41, C6 = 42, D6 = 43, E6 = 44, F6 = 45, G6 = 46, H6 = 47,
    A7 = 48, B7 = 49, C7 = 50, D7 = 51, E7 = 52, F7 = 53, G7 = 54, H7 = 55,
    A8 = 56, B8 = 57, C8 = 58, D8 = 59, E8 = 60, F8 = 61, G8 = 62, H8 = 63,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_combine_file_and_rank() {
        assert_eq!(Square::new(File::A, Rank::R1), Square::A1);
        assert_eq!(Square::new(File::E, Rank::R4), Square::E4);
        assert_eq!(Square::H8.index(), 63);
        assert_eq!(Square::E4.file(), File::E);
        assert_eq!(Square::E4.rank(), Rank::R4);
    }

    #[test]
    fn offsets_stay_on_the_board() {
        assert_eq!(Square::E4.offset(1, 1), Some(Square::F5));
        assert_eq!(Square::E4.offset(0, -2), Some(Square::E2));
        assert_eq!(Square::A1.offset(-1, 0), None);
        assert_eq!(Square::H8.offset(0, 1), None);
    }

    #[test]
    fn square_names_round_trip() {
        for square in Square::all() {
            assert_eq!(Square::from_name(&square.to_string()), Some(square));
        }
        assert_eq!(Square::from_name("i9"), None);
        assert_eq!(Square::from_name("e"), None);
        assert_eq!(Square::from_name("e44"), None);
    }
}
