//! Forsyth–Edwards Notation: the standard text format for a position.
//!
//! A FEN record has six space-separated fields:
//!
//! ```text
//! rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1
//! └──────────────┬───────────────┘ │ └┬─┘ │ │ │
//!        piece placement           │  │   │ │ └ fullmove number
//!    (rank 8 first, digits =       │  │   │ └ halfmove clock
//!     runs of empty squares)       │  │   └ en passant target
//!                                  │  └ castling rights
//!                                  └ side to move
//! ```
//!
//! The parser accepts records that omit the two clocks (as EPD test
//! positions often do), defaulting them to `0` and `1`.

use std::fmt;
use std::str::FromStr;

use crate::castling::{CastleSide, CastlingRights};
use crate::piece::{Color, Piece, PieceKind};
use crate::position::Position;
use crate::square::{File, Rank, Square};

/// The FEN of the standard starting position.
pub const STARTING_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Why a FEN string could not be parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FenError {
    /// The record does not have 4, 5, or 6 fields.
    WrongNumberOfFields(usize),
    /// The piece placement field is malformed.
    InvalidPiecePlacement,
    /// Each side needs exactly one king.
    WrongKingCount,
    /// A pawn stands on the first or last rank, where pawns cannot exist.
    PawnOnBackRank,
    /// The side-to-move field is not `w` or `b`.
    InvalidSideToMove,
    /// The castling field contains an unknown or repeated letter.
    InvalidCastlingField,
    /// A castling right is claimed but its king or rook is not on its
    /// starting square.
    InconsistentCastlingRights,
    /// The en passant field is not `-` or a valid square on the right rank.
    InvalidEnPassant,
    /// A clock field is not a number.
    InvalidClock,
}

impl fmt::Display for FenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FenError::WrongNumberOfFields(n) => {
                write!(f, "expected 4 to 6 FEN fields, found {n}")
            }
            FenError::InvalidPiecePlacement => {
                write!(f, "piece placement must describe 8 ranks of 8 squares")
            }
            FenError::WrongKingCount => write!(f, "each side must have exactly one king"),
            FenError::PawnOnBackRank => write!(f, "pawns cannot stand on the first or last rank"),
            FenError::InvalidSideToMove => write!(f, "side to move must be 'w' or 'b'"),
            FenError::InvalidCastlingField => {
                write!(f, "castling field must be '-' or letters from 'KQkq'")
            }
            FenError::InconsistentCastlingRights => {
                write!(
                    f,
                    "a castling right requires its king and rook on their home squares"
                )
            }
            FenError::InvalidEnPassant => {
                write!(f, "en passant field must be '-' or a square on rank 3 or 6")
            }
            FenError::InvalidClock => write!(f, "clock fields must be numbers"),
        }
    }
}

impl std::error::Error for FenError {}

impl Position {
    /// Parses a position from a FEN record.
    pub fn from_fen(fen: &str) -> Result<Position, FenError> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if !(4..=6).contains(&fields.len()) {
            return Err(FenError::WrongNumberOfFields(fields.len()));
        }

        let pieces = parse_piece_placement(fields[0])?;
        let side_to_move = parse_side_to_move(fields[1])?;
        let castling = parse_castling(fields[2], &pieces)?;
        let en_passant = parse_en_passant(fields[3], side_to_move)?;
        let halfmove_clock = match fields.get(4) {
            Some(field) => field.parse().map_err(|_| FenError::InvalidClock)?,
            None => 0,
        };
        let fullmove_number = match fields.get(5) {
            Some(field) => field.parse().map_err(|_| FenError::InvalidClock)?,
            None => 1,
        };

        Ok(Position::from_parts(
            pieces,
            side_to_move,
            castling,
            en_passant,
            halfmove_clock,
            fullmove_number,
        ))
    }

    /// Formats this position as a FEN record.
    pub fn to_fen(&self) -> String {
        let mut fen = String::new();

        // Piece placement, rank 8 down to rank 1, empty squares run-length
        // encoded as digits.
        for rank in Rank::ALL.iter().rev() {
            let mut empty_run = 0;
            for file in File::ALL {
                match self.piece_at(Square::new(file, *rank)) {
                    Some(piece) => {
                        if empty_run > 0 {
                            fen.push(char::from_digit(empty_run, 10).unwrap());
                            empty_run = 0;
                        }
                        fen.push(piece.fen_letter());
                    }
                    None => empty_run += 1,
                }
            }
            if empty_run > 0 {
                fen.push(char::from_digit(empty_run, 10).unwrap());
            }
            if *rank != Rank::R1 {
                fen.push('/');
            }
        }

        fen.push(' ');
        fen.push(match self.side_to_move() {
            Color::White => 'w',
            Color::Black => 'b',
        });

        fen.push(' ');
        let castling_start = fen.len();
        for (color, side, letter) in [
            (Color::White, CastleSide::Kingside, 'K'),
            (Color::White, CastleSide::Queenside, 'Q'),
            (Color::Black, CastleSide::Kingside, 'k'),
            (Color::Black, CastleSide::Queenside, 'q'),
        ] {
            if self.castling().allows(color, side) {
                fen.push(letter);
            }
        }
        if fen.len() == castling_start {
            fen.push('-');
        }

        match self.en_passant() {
            Some(square) => fen.push_str(&format!(" {square}")),
            None => fen.push_str(" -"),
        }

        fen.push_str(&format!(
            " {} {}",
            self.halfmove_clock(),
            self.fullmove_number()
        ));
        fen
    }
}

impl FromStr for Position {
    type Err = FenError;

    fn from_str(fen: &str) -> Result<Position, FenError> {
        Position::from_fen(fen)
    }
}

/// Parses the piece placement field into a list of occupied squares.
fn parse_piece_placement(field: &str) -> Result<Vec<(Square, Piece)>, FenError> {
    let ranks: Vec<&str> = field.split('/').collect();
    if ranks.len() != 8 {
        return Err(FenError::InvalidPiecePlacement);
    }

    let mut pieces = Vec::with_capacity(32);
    // FEN lists rank 8 first.
    for (row, rank_field) in ranks.iter().enumerate() {
        let rank = Rank::from_index(7 - row);
        let mut file = 0usize;
        let mut previous_was_digit = false;
        for symbol in rank_field.chars() {
            if let Some(run) = symbol.to_digit(10) {
                // Two digits in a row (like "44") would be a sneaky way to
                // write a malformed rank, so reject them.
                if previous_was_digit || !(1..=8).contains(&run) {
                    return Err(FenError::InvalidPiecePlacement);
                }
                file += run as usize;
                previous_was_digit = true;
            } else {
                let piece =
                    Piece::from_fen_letter(symbol).ok_or(FenError::InvalidPiecePlacement)?;
                if file >= 8 {
                    return Err(FenError::InvalidPiecePlacement);
                }
                let square = Square::new(File::from_index(file), rank);
                if piece.kind == PieceKind::Pawn && matches!(rank, Rank::R1 | Rank::R8) {
                    return Err(FenError::PawnOnBackRank);
                }
                pieces.push((square, piece));
                file += 1;
                previous_was_digit = false;
            }
        }
        if file != 8 {
            return Err(FenError::InvalidPiecePlacement);
        }
    }

    for color in Color::ALL {
        let kings = pieces
            .iter()
            .filter(|(_, piece)| *piece == Piece::new(color, PieceKind::King))
            .count();
        if kings != 1 {
            return Err(FenError::WrongKingCount);
        }
    }
    Ok(pieces)
}

fn parse_side_to_move(field: &str) -> Result<Color, FenError> {
    match field {
        "w" => Ok(Color::White),
        "b" => Ok(Color::Black),
        _ => Err(FenError::InvalidSideToMove),
    }
}

/// Parses the castling field and checks each claimed right against the
/// actual piece placement: a right without its king and rook at home could
/// never have survived a real game, and move generation relies on them
/// being there.
fn parse_castling(field: &str, pieces: &[(Square, Piece)]) -> Result<CastlingRights, FenError> {
    let mut rights = CastlingRights::NONE;
    if field != "-" {
        for letter in field.chars() {
            let (color, side) = match letter {
                'K' => (Color::White, CastleSide::Kingside),
                'Q' => (Color::White, CastleSide::Queenside),
                'k' => (Color::Black, CastleSide::Kingside),
                'q' => (Color::Black, CastleSide::Queenside),
                _ => return Err(FenError::InvalidCastlingField),
            };
            if rights.allows(color, side) {
                return Err(FenError::InvalidCastlingField); // repeated letter
            }
            rights.grant(color, side);
        }
    }

    let piece_at = |square: Square| {
        pieces
            .iter()
            .find(|(occupied, _)| *occupied == square)
            .map(|(_, piece)| *piece)
    };
    for color in Color::ALL {
        let rank = color.back_rank();
        for side in CastleSide::ALL {
            if !rights.allows(color, side) {
                continue;
            }
            let king_home =
                piece_at(Square::new(File::E, rank)) == Some(Piece::new(color, PieceKind::King));
            let rook_home = piece_at(Square::new(side.rook_file(), rank))
                == Some(Piece::new(color, PieceKind::Rook));
            if !king_home || !rook_home {
                return Err(FenError::InconsistentCastlingRights);
            }
        }
    }
    Ok(rights)
}

fn parse_en_passant(field: &str, side_to_move: Color) -> Result<Option<Square>, FenError> {
    if field == "-" {
        return Ok(None);
    }
    let square = Square::from_name(field).ok_or(FenError::InvalidEnPassant)?;
    // The target sits behind the pawn that just double-pushed: on rank 3
    // when White pushed (Black to move) and rank 6 when Black pushed.
    let expected_rank = match side_to_move {
        Color::White => Rank::R6,
        Color::Black => Rank::R3,
    };
    if square.rank() != expected_rank {
        return Err(FenError::InvalidEnPassant);
    }
    Ok(Some(square))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_starting_position_round_trips() {
        assert_eq!(Position::start().to_fen(), STARTING_FEN);
    }

    #[test]
    fn positions_round_trip_through_fen() {
        let fens = [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
            "4k3/8/8/8/8/8/8/4K3 b - - 42 99",
        ];
        for fen in fens {
            let position = Position::from_fen(fen).unwrap();
            assert_eq!(position.to_fen(), fen, "round-tripping {fen}");
        }
    }

    #[test]
    fn missing_clocks_get_defaults() {
        let position =
            Position::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -")
                .unwrap();
        assert_eq!(position.halfmove_clock(), 0);
        assert_eq!(position.fullmove_number(), 1);
    }

    #[test]
    fn uncapturable_en_passant_squares_are_dropped() {
        // After 1. e4 there is no black pawn that can capture on e3, so the
        // parsed position records no en passant square even though the FEN
        // names one.
        let position =
            Position::from_fen("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1")
                .unwrap();
        assert_eq!(position.en_passant(), None);

        // With a black pawn on d4 the square is kept.
        let position =
            Position::from_fen("rnbqkbnr/ppp1pppp/8/8/3pP3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 2")
                .unwrap();
        assert_eq!(position.en_passant(), Some(Square::E3));
    }

    #[test]
    fn malformed_records_are_rejected() {
        use FenError::*;
        let cases = [
            ("far too few", WrongNumberOfFields(3)),
            ("8/8/8/8/8/8/8 w - -", InvalidPiecePlacement),
            ("9/8/8/8/8/8/8/8 w - -", InvalidPiecePlacement),
            ("44/8/8/8/8/8/8/8 w - -", InvalidPiecePlacement),
            ("8/8/8/8/8/8/8/8 w - -", WrongKingCount),
            ("kk6/8/8/8/8/8/8/K7 w - -", WrongKingCount),
            ("P3k3/8/8/8/8/8/8/4K3 w - -", PawnOnBackRank),
            ("4k3/8/8/8/8/8/8/4K3 x - -", InvalidSideToMove),
            ("4k3/8/8/8/8/8/8/4K3 w KK -", InvalidCastlingField),
            ("4k3/8/8/8/8/8/8/4K3 w K -", InconsistentCastlingRights),
            ("4k3/8/8/8/8/8/8/4K3 w - e5", InvalidEnPassant),
            ("4k3/8/8/8/8/8/8/4K3 w - - x 1", InvalidClock),
        ];
        for (fen, expected) in cases {
            assert_eq!(Position::from_fen(fen), Err(expected), "parsing {fen:?}");
        }
    }
}
