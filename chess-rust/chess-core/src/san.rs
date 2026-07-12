//! Standard Algebraic Notation — reading and writing moves as humans do.
//!
//! SAN is defined relative to a position: `Nf3` only means something once you
//! know where the knights are. Both directions therefore live on
//! [`Position`].
//!
//! Parsing takes a deliberately simple approach: instead of dissecting the
//! input with a grammar, it renders the SAN of every legal move and looks for
//! a match. A position has at most a few dozen legal moves, so this is
//! instant, and it is *correct by construction* — the parser accepts exactly
//! the strings the formatter produces (plus a few tolerated variants such as
//! `0-0` and omitted check marks).

use crate::castling::CastleSide;
use crate::moves::{Move, MoveKind};
use crate::piece::PieceKind;
use crate::position::Position;
use crate::square::Square;

impl Position {
    /// Formats `mv` — which must be legal in this position — in SAN,
    /// including `+`/`#` marks, e.g. `exd5`, `Nbd7`, `O-O`, `e8=Q#`.
    pub fn to_san(&self, mv: Move) -> String {
        let legal = self.legal_moves();
        let mut san = self.san_body(mv, &legal);

        // A trailing mark shows whether the move gives check or mate.
        let after = self.make(mv);
        if after.in_check() {
            san.push(if after.legal_moves().is_empty() {
                '#'
            } else {
                '+'
            });
        }
        san
    }

    /// Parses a move written in SAN, if it names a legal move.
    ///
    /// Check and mate marks, `!`/`?` annotations, and zeros instead of Os in
    /// castling are tolerated. Returns `None` for anything that is not a
    /// legal move in this position — including ambiguous strings like `Nd2`
    /// when two knights can reach `d2` (SAN requires `Nbd2` or `Nfd2`).
    pub fn parse_san(&self, text: &str) -> Option<Move> {
        let text = text.trim().trim_end_matches(['+', '#', '!', '?']);
        // Zeros are tolerated instead of Os, but only for castling.
        let text = match text {
            "0-0" => "O-O",
            "0-0-0" => "O-O-O",
            other => other,
        };
        let legal = self.legal_moves();
        legal
            .iter()
            .copied()
            .find(|&mv| self.san_body(mv, &legal) == text)
    }

    /// Parses a move in UCI coordinate notation (`e2e4`, `e7e8q`), if it
    /// names a legal move.
    pub fn parse_uci(&self, text: &str) -> Option<Move> {
        let text = text.trim();
        if !(4..=5).contains(&text.len()) {
            return None;
        }
        let from = Square::from_name(text.get(0..2)?)?;
        let to = Square::from_name(text.get(2..4)?)?;
        let promotion = match text.get(4..5) {
            Some(letter) => Some(PieceKind::from_letter(
                letter.chars().next()?.to_ascii_uppercase(),
            )?),
            None => None,
        };
        self.find_move(from, to, promotion)
    }

    /// Parses a move written either in SAN or in UCI notation.
    pub fn parse_move(&self, text: &str) -> Option<Move> {
        self.parse_san(text).or_else(|| self.parse_uci(text))
    }

    /// The SAN of `mv` without check or mate marks.
    fn san_body(&self, mv: Move, legal: &[Move]) -> String {
        match mv.kind {
            MoveKind::Castle(CastleSide::Kingside) => return "O-O".to_string(),
            MoveKind::Castle(CastleSide::Queenside) => return "O-O-O".to_string(),
            _ => {}
        }

        let piece = self
            .piece_at(mv.from)
            .expect("a move's from-square is occupied");

        let mut san = String::new();
        if piece.kind == PieceKind::Pawn {
            // Pawn captures are written with the origin file: "exd5".
            if mv.is_capture() {
                san.push(mv.from.file().letter());
            }
        } else {
            san.push(piece.kind.letter());
            san.push_str(&self.disambiguation(mv, piece.kind, legal));
        }
        if mv.is_capture() {
            san.push('x');
        }
        san.push_str(&mv.to.to_string());
        if let Some(promotion) = mv.promotion() {
            san.push('=');
            san.push(promotion.letter());
        }
        san
    }

    /// The disambiguation needed after a piece letter: nothing if only one
    /// piece of this kind can reach the destination, otherwise the origin
    /// file if that settles it, else the origin rank, else both ("Qh4e1").
    fn disambiguation(&self, mv: Move, kind: PieceKind, legal: &[Move]) -> String {
        let rivals: Vec<Square> = legal
            .iter()
            .filter(|other| {
                other.to == mv.to
                    && other.from != mv.from
                    && self.piece_at(other.from).map(|p| p.kind) == Some(kind)
            })
            .map(|other| other.from)
            .collect();

        if rivals.is_empty() {
            String::new()
        } else if rivals.iter().all(|rival| rival.file() != mv.from.file()) {
            mv.from.file().letter().to_string()
        } else if rivals.iter().all(|rival| rival.rank() != mv.from.rank()) {
            mv.from.rank().digit().to_string()
        } else {
            mv.from.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn san_round_trip(fen: &str, san: &str) {
        let position: Position = fen.parse().unwrap();
        let mv = position
            .parse_san(san)
            .unwrap_or_else(|| panic!("{san} should parse in {fen}"));
        assert_eq!(position.to_san(mv), san, "formatting {san} back");
    }

    #[test]
    fn simple_moves_and_captures() {
        san_round_trip(crate::fen::STARTING_FEN, "e4");
        san_round_trip(crate::fen::STARTING_FEN, "Nf3");
        san_round_trip(
            "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
            "exd5",
        );
    }

    #[test]
    fn castling_and_checks() {
        san_round_trip("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", "O-O");
        san_round_trip("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1", "O-O-O");
        // Zeros are tolerated on input.
        let position: Position = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1".parse().unwrap();
        assert!(position.parse_san("0-0-0").is_some());
    }

    #[test]
    fn check_and_mate_marks() {
        // Scholar's mate: Qxf7#.
        let position: Position =
            "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5Q2/PPPP1PPP/RNB1K1NR w KQkq - 4 4"
                .parse()
                .unwrap();
        let mv = position.parse_san("Qxf7").unwrap();
        assert_eq!(position.to_san(mv), "Qxf7#");
        // parse_san tolerates the mark being present or absent.
        assert_eq!(position.parse_san("Qxf7#"), Some(mv));
    }

    #[test]
    fn knights_disambiguate_by_file() {
        // Knights on b1 and f3 can both reach the empty d2 square.
        let fen = "4k3/8/8/8/8/5N2/8/1N2K3 w - - 0 1";
        let position: Position = fen.parse().unwrap();
        assert!(
            position.parse_san("Nd2").is_none(),
            "ambiguous SAN rejected"
        );
        san_round_trip(fen, "Nbd2");
    }

    #[test]
    fn promotions() {
        san_round_trip("8/P6k/8/8/8/8/8/K7 w - - 0 1", "a8=Q");
        san_round_trip("8/P6k/8/8/8/8/8/K7 w - - 0 1", "a8=N");
    }

    #[test]
    fn uci_parsing() {
        let position = Position::start();
        let mv = position.parse_uci("e2e4").unwrap();
        assert_eq!((mv.from, mv.to), (Square::E2, Square::E4));
        assert!(position.parse_uci("e2e5").is_none());
        assert!(position.parse_uci("nonsense").is_none());

        let promotion: Position = "8/P6k/8/8/8/8/8/K7 w - - 0 1".parse().unwrap();
        let mv = promotion.parse_uci("a7a8q").unwrap();
        assert_eq!(mv.promotion(), Some(PieceKind::Queen));
    }
}
