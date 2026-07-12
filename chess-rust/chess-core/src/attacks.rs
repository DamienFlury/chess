//! Attack bitboards: which squares a piece on a given square attacks.
//!
//! # Leapers and sliders
//!
//! Chess pieces fall into two families:
//!
//! * **Leapers** (pawn, knight, king) attack a fixed pattern of squares that
//!   never depends on other pieces. Their attacks are precomputed at compile
//!   time into 64-entry lookup tables.
//! * **Sliders** (bishop, rook, queen) attack along rays that stop at the
//!   first occupied square. This module uses the *classical ray-scan*
//!   approach: for each of the 8 directions and 64 squares we precompute the
//!   full ray to the edge of the board, then at runtime cut the ray short at
//!   the first *blocker*.
//!
//! # Cutting a ray at its first blocker
//!
//! Take the ray from the sliding piece, intersect it with the occupied
//! squares to find the blockers, and pick the blocker *nearest the piece*:
//! the lowest set bit for "positive" directions (towards `h8`, i.e. rising
//! square index) and the highest set bit for "negative" ones. Everything
//! *behind* that blocker is exactly the precomputed ray starting *from* the
//! blocker, so one XOR removes it — and conveniently leaves the blocker's own
//! square attacked, which is what capture generation wants:
//!
//! ```text
//! ray(from)            . . X X X X X X      occupied  . . . . X . X .
//! blockers = ray & occ . . . . X . X .      nearest blocker: the X at index 4
//! ray(blocker)         . . . . . X X X
//! attacks = ray ^ ray(blocker)  →  . . X X X . . .
//! ```
//!
//! The classical approach is simple, branch-light, and plenty fast for a
//! rules engine. Serious search engines use *magic bitboards* instead — a
//! perfect-hash lookup that answers the same query in one multiply — at the
//! cost of considerably more setup machinery.

use crate::bitboard::Bitboard;
use crate::piece::{Color, PieceKind};
use crate::square::Square;

/// The squares a pawn of `color` on `square` attacks (captures only —
/// forward pushes are not attacks).
pub fn pawn(color: Color, square: Square) -> Bitboard {
    PAWN_ATTACKS[color.index()][square.index()]
}

/// The squares a knight on `square` attacks.
pub fn knight(square: Square) -> Bitboard {
    KNIGHT_ATTACKS[square.index()]
}

/// The squares a king on `square` attacks (castling is not an attack).
pub fn king(square: Square) -> Bitboard {
    KING_ATTACKS[square.index()]
}

/// The squares a bishop on `square` attacks, given the occupied squares.
pub fn bishop(square: Square, occupied: Bitboard) -> Bitboard {
    ray_attacks(Direction::NorthEast, square, occupied)
        | ray_attacks(Direction::NorthWest, square, occupied)
        | ray_attacks(Direction::SouthEast, square, occupied)
        | ray_attacks(Direction::SouthWest, square, occupied)
}

/// The squares a rook on `square` attacks, given the occupied squares.
pub fn rook(square: Square, occupied: Bitboard) -> Bitboard {
    ray_attacks(Direction::North, square, occupied)
        | ray_attacks(Direction::East, square, occupied)
        | ray_attacks(Direction::South, square, occupied)
        | ray_attacks(Direction::West, square, occupied)
}

/// The squares a queen on `square` attacks, given the occupied squares.
pub fn queen(square: Square, occupied: Bitboard) -> Bitboard {
    bishop(square, occupied) | rook(square, occupied)
}

/// The squares a non-pawn piece of `kind` on `square` attacks.
///
/// Pawns are excluded because their attacks depend on colour; use [`pawn`].
/// Having one entry point for all symmetric pieces keeps move generation and
/// attack detection down to a single loop each.
pub fn piece(kind: PieceKind, square: Square, occupied: Bitboard) -> Bitboard {
    match kind {
        PieceKind::Pawn => panic!("pawn attacks depend on colour; use attacks::pawn"),
        PieceKind::Knight => knight(square),
        PieceKind::Bishop => bishop(square, occupied),
        PieceKind::Rook => rook(square, occupied),
        PieceKind::Queen => queen(square, occupied),
        PieceKind::King => king(square),
    }
}

/// One of the eight ray directions of the compass, from White's perspective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Direction {
    const COUNT: usize = 8;

    /// The `(file, rank)` step this direction takes per square.
    const fn step(self) -> (i8, i8) {
        match self {
            Direction::North => (0, 1),
            Direction::NorthEast => (1, 1),
            Direction::East => (1, 0),
            Direction::SouthEast => (1, -1),
            Direction::South => (0, -1),
            Direction::SouthWest => (-1, -1),
            Direction::West => (-1, 0),
            Direction::NorthWest => (-1, 1),
        }
    }

    /// Whether stepping in this direction *increases* the square index.
    ///
    /// Determines which end of the blocker set is nearest the sliding piece:
    /// the lowest bit for positive directions, the highest for negative ones.
    const fn is_positive(self) -> bool {
        let (file_step, rank_step) = self.step();
        rank_step > 0 || (rank_step == 0 && file_step > 0)
    }
}

/// The squares a slider on `from` attacks along one direction, cut short at
/// the first occupied square (which is itself included, as a possible capture).
fn ray_attacks(direction: Direction, from: Square, occupied: Bitboard) -> Bitboard {
    let ray = RAYS[direction as usize][from.index()];
    let blockers = ray & occupied;
    let nearest_blocker = if direction.is_positive() {
        blockers.first()
    } else {
        blockers.last()
    };
    match nearest_blocker {
        Some(blocker) => ray ^ RAYS[direction as usize][blocker.index()],
        None => ray,
    }
}

// ---------------------------------------------------------------------------
// Table construction (compile time)
//
// The tables below are built by `const fn`s, so they cost nothing at runtime
// and need no lazy initialisation. Const contexts restrict us to `while`
// loops and integer arithmetic, hence the slightly spartan style.
// ---------------------------------------------------------------------------

/// For each direction and square: every square from there to the board edge.
static RAYS: [[Bitboard; Square::COUNT]; Direction::COUNT] = build_rays();

/// Knight attacks for each square.
static KNIGHT_ATTACKS: [Bitboard; Square::COUNT] = build_leaper_table(&[
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
]);

/// King attacks for each square.
static KING_ATTACKS: [Bitboard; Square::COUNT] = build_leaper_table(&[
    (0, 1),
    (1, 1),
    (1, 0),
    (1, -1),
    (0, -1),
    (-1, -1),
    (-1, 0),
    (-1, 1),
]);

/// Pawn attacks for each colour and square, including the (unreachable)
/// back ranks so the table can be indexed by any square.
static PAWN_ATTACKS: [[Bitboard; Square::COUNT]; Color::COUNT] = [
    build_leaper_table(&[(-1, 1), (1, 1)]), // White attacks upwards.
    build_leaper_table(&[(-1, -1), (1, -1)]), // Black attacks downwards.
];

/// Sets the bit for (`file`, `rank`) if that square is on the board.
const fn set_if_on_board(bits: u64, file: i8, rank: i8) -> u64 {
    if 0 <= file && file < 8 && 0 <= rank && rank < 8 {
        bits | 1 << (rank * 8 + file)
    } else {
        bits
    }
}

/// Builds a 64-entry table for a leaper with the given `(file, rank)` offsets.
const fn build_leaper_table(offsets: &[(i8, i8)]) -> [Bitboard; Square::COUNT] {
    let mut table = [Bitboard::EMPTY; Square::COUNT];
    let mut square = 0;
    while square < Square::COUNT {
        let file = (square % 8) as i8;
        let rank = (square / 8) as i8;
        let mut bits = 0u64;
        let mut i = 0;
        while i < offsets.len() {
            let (file_step, rank_step) = offsets[i];
            bits = set_if_on_board(bits, file + file_step, rank + rank_step);
            i += 1;
        }
        table[square] = Bitboard::from_bits(bits);
        square += 1;
    }
    table
}

/// Builds the full ray from each square in each direction, excluding the
/// starting square itself.
const fn build_rays() -> [[Bitboard; Square::COUNT]; Direction::COUNT] {
    // Must match the discriminant order of `Direction`.
    let steps = [
        Direction::North.step(),
        Direction::NorthEast.step(),
        Direction::East.step(),
        Direction::SouthEast.step(),
        Direction::South.step(),
        Direction::SouthWest.step(),
        Direction::West.step(),
        Direction::NorthWest.step(),
    ];
    let mut table = [[Bitboard::EMPTY; Square::COUNT]; Direction::COUNT];
    let mut direction = 0;
    while direction < Direction::COUNT {
        let (file_step, rank_step) = steps[direction];
        let mut square = 0;
        while square < Square::COUNT {
            let mut bits = 0u64;
            let mut file = (square % 8) as i8 + file_step;
            let mut rank = (square / 8) as i8 + rank_step;
            while 0 <= file && file < 8 && 0 <= rank && rank < 8 {
                bits |= 1 << (rank * 8 + file);
                file += file_step;
                rank += rank_step;
            }
            table[direction][square] = Bitboard::from_bits(bits);
            square += 1;
        }
        direction += 1;
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn squares(bitboard: Bitboard) -> Vec<Square> {
        bitboard.into_iter().collect()
    }

    #[test]
    fn knight_in_the_centre_attacks_eight_squares() {
        assert_eq!(knight(Square::E4).count(), 8);
        assert!(knight(Square::E4).contains(Square::F6));
        assert!(knight(Square::E4).contains(Square::D2));
    }

    #[test]
    fn knight_in_the_corner_attacks_two_squares() {
        assert_eq!(squares(knight(Square::A1)), vec![Square::C2, Square::B3]);
    }

    #[test]
    fn king_attacks_its_neighbourhood() {
        assert_eq!(king(Square::E4).count(), 8);
        assert_eq!(king(Square::A1).count(), 3);
        assert_eq!(king(Square::H4).count(), 5);
    }

    #[test]
    fn pawns_attack_diagonally_forward() {
        assert_eq!(
            squares(pawn(Color::White, Square::E4)),
            vec![Square::D5, Square::F5]
        );
        assert_eq!(
            squares(pawn(Color::Black, Square::E4)),
            vec![Square::D3, Square::F3]
        );
        // Edge pawns attack a single square.
        assert_eq!(squares(pawn(Color::White, Square::A2)), vec![Square::B3]);
    }

    #[test]
    fn rook_on_an_empty_board_attacks_its_file_and_rank() {
        let attacks = rook(Square::D4, Bitboard::EMPTY);
        assert_eq!(attacks.count(), 14);
        assert!(attacks.contains(Square::D8));
        assert!(attacks.contains(Square::A4));
        assert!(!attacks.contains(Square::E5));
    }

    #[test]
    fn rook_attacks_stop_at_the_first_blocker() {
        let occupied = Bitboard::from_square(Square::D6) | Bitboard::from_square(Square::B4);
        let attacks = rook(Square::D4, occupied);
        // The blockers themselves are attacked (they could be captured) …
        assert!(attacks.contains(Square::D6));
        assert!(attacks.contains(Square::B4));
        // … but nothing behind them is.
        assert!(!attacks.contains(Square::D7));
        assert!(!attacks.contains(Square::A4));
        // Unobstructed rays still reach the edge.
        assert!(attacks.contains(Square::H4));
        assert!(attacks.contains(Square::D1));
    }

    #[test]
    fn bishop_attacks_stop_at_the_first_blocker() {
        let occupied = Bitboard::from_square(Square::F6);
        let attacks = bishop(Square::D4, occupied);
        assert!(attacks.contains(Square::F6));
        assert!(!attacks.contains(Square::G7));
        assert!(attacks.contains(Square::A1));
        assert!(attacks.contains(Square::A7));
    }

    #[test]
    fn queen_combines_rook_and_bishop() {
        let occupied = Bitboard::from_square(Square::D6);
        assert_eq!(
            queen(Square::D4, occupied),
            rook(Square::D4, occupied) | bishop(Square::D4, occupied)
        );
    }
}
