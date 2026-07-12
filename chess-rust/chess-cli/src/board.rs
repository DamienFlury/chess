//! Rendering a position as a colourful terminal board.

use std::fmt::Write;

use chess_core::{Color, File, Move, Piece, Position, Rank, Square};

/// ANSI escape prefix.
const ESC: &str = "\x1b[";

/// 256-colour palette entries for the board and pieces.
mod palette {
    /// Light squares: a warm tan.
    pub const LIGHT_SQUARE: u8 = 180;
    /// Dark squares: a muted brown.
    pub const DARK_SQUARE: u8 = 94;
    /// The endpoints of the move just played, on light and dark squares.
    pub const LIGHT_SQUARE_HIGHLIGHT: u8 = 186;
    pub const DARK_SQUARE_HIGHLIGHT: u8 = 100;
    /// White pieces.
    pub const WHITE_PIECE: u8 = 231;
    /// Black pieces.
    pub const BLACK_PIECE: u8 = 16;
}

/// Renders `position` from White's point of view, highlighting the endpoints
/// of `last_move`, with file and rank labels around the edge.
pub fn render(position: &Position, last_move: Option<Move>) -> String {
    let mut out = String::new();

    for rank in Rank::ALL.iter().rev() {
        write!(out, " {} ", rank.digit()).unwrap();
        for file in File::ALL {
            let square = Square::new(file, *rank);
            let background = background_for(square, last_move);
            match position.piece_at(square) {
                Some(piece) => {
                    let foreground = match piece.color {
                        Color::White => palette::WHITE_PIECE,
                        Color::Black => palette::BLACK_PIECE,
                    };
                    write!(
                        out,
                        "{ESC}38;5;{foreground}m{ESC}48;5;{background}m{} ",
                        symbol(piece)
                    )
                    .unwrap();
                }
                None => write!(out, "{ESC}48;5;{background}m  ").unwrap(),
            }
        }
        writeln!(out, "{ESC}0m").unwrap();
    }
    out.push_str("   a b c d e f g h");
    out
}

/// The background colour for a square, brightened if it was an endpoint of
/// the last move.
fn background_for(square: Square, last_move: Option<Move>) -> u8 {
    let is_light = (square.file().index() + square.rank().index()) % 2 == 1;
    let is_highlighted = last_move.is_some_and(|mv| mv.from == square || mv.to == square);
    match (is_light, is_highlighted) {
        (true, false) => palette::LIGHT_SQUARE,
        (true, true) => palette::LIGHT_SQUARE_HIGHLIGHT,
        (false, false) => palette::DARK_SQUARE,
        (false, true) => palette::DARK_SQUARE_HIGHLIGHT,
    }
}

/// The glyph for a piece. Both colours use the *filled* symbol set and are
/// told apart by foreground colour: the outlined "white" glyphs (♘) render
/// inconsistently across terminal fonts, while the filled ones (♞) are solid
/// everywhere.
fn symbol(piece: Piece) -> char {
    Piece::new(Color::Black, piece.kind).unicode_symbol()
}
