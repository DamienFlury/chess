//! The [`Position`]: a full snapshot of a game in progress.
//!
//! # Representation
//!
//! The board is stored as eight bitboards: one per piece kind (shared by both
//! colours) plus one per colour. A white rook is a square whose bit is set in
//! both `piece_bitboards[Rook]` and `color_bitboards[White]`. This is the
//! standard compact layout: any set of interest — "black's sliding pieces",
//! "all occupied squares" — is one or two bitwise operations away.
//!
//! # Copy-make
//!
//! [`Position::make`] returns a *new* position instead of mutating in place.
//! A position is only 80 bytes, so copying is cheap, and copy-make keeps every
//! function that "tries out" a move (legality filtering, SAN disambiguation,
//! perft) trivially correct — there is no undo bookkeeping to get wrong.
//! Search engines that visit millions of nodes per second often prefer
//! make/unmake with incremental updates; a rules engine has no need.

use crate::attacks;
use crate::bitboard::Bitboard;
use crate::castling::CastlingRights;
use crate::moves::{Move, MoveKind};
use crate::piece::{Color, Piece, PieceKind};
use crate::square::Square;

/// A chess position: piece placement plus everything else the rules need to
/// know (side to move, castling rights, en passant, and the move clocks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    /// One bitboard per piece kind, both colours mixed together.
    piece_bitboards: [Bitboard; PieceKind::COUNT],
    /// One bitboard per colour, all piece kinds mixed together.
    color_bitboards: [Bitboard; Color::COUNT],
    /// The side whose turn it is.
    side_to_move: Color,
    /// Which castling moves are still available.
    castling: CastlingRights,
    /// The square a pawn just skipped with a double push, if an enemy pawn is
    /// in place to capture onto it (see [`Position::en_passant`]).
    en_passant: Option<Square>,
    /// Half-moves since the last capture or pawn move (for the fifty-move rule).
    halfmove_clock: u32,
    /// The number of the current full move, starting at 1.
    fullmove_number: u32,
}

impl Position {
    /// The standard starting position.
    pub fn start() -> Position {
        Position::from_fen(crate::fen::STARTING_FEN).expect("the starting FEN is valid")
    }

    /// Builds a position from parts. Only `fen` needs this; everything else
    /// starts from [`Position::start`] and applies moves.
    pub(crate) fn from_parts(
        pieces: impl IntoIterator<Item = (Square, Piece)>,
        side_to_move: Color,
        castling: CastlingRights,
        en_passant: Option<Square>,
        halfmove_clock: u32,
        fullmove_number: u32,
    ) -> Position {
        let mut position = Position {
            piece_bitboards: [Bitboard::EMPTY; PieceKind::COUNT],
            color_bitboards: [Bitboard::EMPTY; Color::COUNT],
            side_to_move,
            castling,
            en_passant: None,
            halfmove_clock,
            fullmove_number,
        };
        for (square, piece) in pieces {
            position.put_piece(square, piece);
        }
        position.en_passant =
            en_passant.filter(|&sq| position.en_passant_is_capturable(sq, side_to_move));
        position
    }

    // -----------------------------------------------------------------------
    // Inspecting the board
    // -----------------------------------------------------------------------

    /// The side whose turn it is.
    pub const fn side_to_move(&self) -> Color {
        self.side_to_move
    }

    /// Which castling moves are still available.
    pub const fn castling(&self) -> CastlingRights {
        self.castling
    }

    /// The current en passant target square — the square a capturing pawn
    /// would land on — if the last move was a double pawn push *and* an enemy
    /// pawn stands ready to capture onto it.
    ///
    /// Requiring a capturing pawn (rather than recording every double push)
    /// means two positions compare equal exactly when the same moves are
    /// available in both, which is what the threefold-repetition rule needs.
    pub const fn en_passant(&self) -> Option<Square> {
        self.en_passant
    }

    /// Half-moves since the last capture or pawn move.
    pub const fn halfmove_clock(&self) -> u32 {
        self.halfmove_clock
    }

    /// The number of the current full move, starting at 1 and incremented
    /// after each of Black's moves.
    pub const fn fullmove_number(&self) -> u32 {
        self.fullmove_number
    }

    /// The squares occupied by `color`'s pieces of the given `kind`.
    pub fn pieces(&self, color: Color, kind: PieceKind) -> Bitboard {
        self.piece_bitboards[kind.index()] & self.color_bitboards[color.index()]
    }

    /// The squares occupied by any of `color`'s pieces.
    pub fn occupied_by(&self, color: Color) -> Bitboard {
        self.color_bitboards[color.index()]
    }

    /// The squares occupied by any piece of either colour.
    pub fn occupied(&self) -> Bitboard {
        self.color_bitboards[Color::White.index()] | self.color_bitboards[Color::Black.index()]
    }

    /// The piece standing on `square`, if any.
    pub fn piece_at(&self, square: Square) -> Option<Piece> {
        let color = if self.occupied_by(Color::White).contains(square) {
            Color::White
        } else if self.occupied_by(Color::Black).contains(square) {
            Color::Black
        } else {
            return None;
        };
        let kind = PieceKind::ALL
            .into_iter()
            .find(|kind| self.piece_bitboards[kind.index()].contains(square))
            .expect("colour and piece bitboards must agree");
        Some(Piece::new(color, kind))
    }

    /// The square of `color`'s king.
    pub fn king_square(&self, color: Color) -> Square {
        self.pieces(color, PieceKind::King)
            .first()
            .expect("every legal position has both kings")
    }

    // -----------------------------------------------------------------------
    // Attack queries
    // -----------------------------------------------------------------------

    /// Whether any piece of `attacker` attacks `square`.
    ///
    /// Uses the symmetry of every piece's attack pattern: a knight on
    /// `square` would attack exactly the squares from which enemy knights
    /// attack `square`, and likewise for kings and sliders. Pawns attack
    /// asymmetrically, so we look outward with our *own* pawn pattern to find
    /// the squares hostile pawns would be capturing from.
    pub fn is_attacked(&self, square: Square, attacker: Color) -> bool {
        let pawns = self.pieces(attacker, PieceKind::Pawn);
        if !(attacks::pawn(attacker.opponent(), square) & pawns).is_empty() {
            return true;
        }
        let occupied = self.occupied();
        [
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Rook,
            PieceKind::Queen,
            PieceKind::King,
        ]
        .into_iter()
        .any(|kind| {
            !(attacks::piece(kind, square, occupied) & self.pieces(attacker, kind)).is_empty()
        })
    }

    /// Whether the side to move's king is in check.
    pub fn in_check(&self) -> bool {
        let us = self.side_to_move;
        self.is_attacked(self.king_square(us), us.opponent())
    }

    // -----------------------------------------------------------------------
    // Making moves
    // -----------------------------------------------------------------------

    /// Plays `mv` and returns the resulting position.
    ///
    /// `mv` must be a legal move in this position — normally one produced by
    /// [`Position::legal_moves`]. Feeding in anything else corrupts the
    /// board; debug builds catch the obvious cases with assertions.
    #[must_use = "make returns the new position; the original is unchanged"]
    pub fn make(&self, mv: Move) -> Position {
        let us = self.side_to_move;
        let them = us.opponent();
        let moving = self
            .piece_at(mv.from)
            .expect("the from-square of a move must be occupied");
        debug_assert_eq!(moving.color, us, "moves must move the side to move's piece");

        let mut next = *self;

        // Remove whatever is being captured. Only en passant captures away
        // from the destination square: the victim pawn sits beside the
        // capturer, on the destination *file* but the origin *rank*.
        if mv.is_capture() {
            let victim_square = match mv.kind {
                MoveKind::EnPassant => Square::new(mv.to.file(), mv.from.rank()),
                _ => mv.to,
            };
            let victim = next.remove_piece(victim_square);
            debug_assert_eq!(victim.color, them, "captures must take an enemy piece");
            debug_assert_ne!(victim.kind, PieceKind::King, "kings are never captured");
        }

        // Move the piece, transforming it if the move is a promotion.
        next.remove_piece(mv.from);
        let placed_kind = mv.promotion().unwrap_or(moving.kind);
        next.put_piece(mv.to, Piece::new(us, placed_kind));

        // Castling also hops the rook over the king.
        if let MoveKind::Castle(side) = mv.kind {
            let rank = us.back_rank();
            let rook = next.remove_piece(Square::new(side.rook_file(), rank));
            debug_assert_eq!(rook.kind, PieceKind::Rook);
            next.put_piece(Square::new(side.rook_target_file(), rank), rook);
        }

        // Any move that touches a king or rook home square — including a
        // capture landing on one — permanently spends the right attached to it.
        next.castling.revoke_for_square(mv.from);
        next.castling.revoke_for_square(mv.to);

        // A double push offers en passant, but only if an enemy pawn can
        // actually take (see `en_passant` for why).
        next.en_passant = match mv.kind {
            MoveKind::DoublePawnPush => {
                let skipped = mv
                    .from
                    .offset(0, us.forward())
                    .expect("the skipped square of a double push is on the board");
                Some(skipped).filter(|&sq| next.en_passant_is_capturable(sq, them))
            }
            _ => None,
        };

        // The fifty-move clock counts half-moves of no "progress": it resets
        // on any capture or pawn move and ticks otherwise.
        next.halfmove_clock = if mv.is_capture() || moving.kind == PieceKind::Pawn {
            0
        } else {
            self.halfmove_clock + 1
        };
        if us == Color::Black {
            next.fullmove_number += 1;
        }
        next.side_to_move = them;
        next
    }

    /// Whether a pawn of `capturer` stands diagonally adjacent to `target`,
    /// ready to capture en passant onto it. A pawn of the *other* colour on
    /// `target` would attack exactly the squares such capturers stand on,
    /// which is the same symmetry trick as in [`Position::is_attacked`].
    ///
    /// Note this deliberately ignores pins: a capture that *looks* available
    /// but would expose the king still counts here. That matches how FEN
    /// records en passant and is the near-universal engine convention.
    fn en_passant_is_capturable(&self, target: Square, capturer: Color) -> bool {
        let capturing_pawns = self.pieces(capturer, PieceKind::Pawn);
        !(attacks::pawn(capturer.opponent(), target) & capturing_pawns).is_empty()
    }

    /// Puts `piece` on `square`, which must be empty.
    fn put_piece(&mut self, square: Square, piece: Piece) {
        debug_assert!(self.piece_at(square).is_none(), "{square} is occupied");
        self.piece_bitboards[piece.kind.index()].insert(square);
        self.color_bitboards[piece.color.index()].insert(square);
    }

    /// Removes and returns the piece on `square`, which must be occupied.
    fn remove_piece(&mut self, square: Square) -> Piece {
        let piece = self
            .piece_at(square)
            .expect("cannot remove a piece from an empty square");
        self.piece_bitboards[piece.kind.index()].remove(square);
        self.color_bitboards[piece.color.index()].remove(square);
        piece
    }

    // -----------------------------------------------------------------------
    // Repetition
    // -----------------------------------------------------------------------

    /// A key identifying this position for the threefold-repetition rule.
    ///
    /// Two positions repeat when the same player has the same moves available
    /// on the same board: piece placement, side to move, castling rights, and
    /// any usable en passant square must all match. The move clocks do *not*
    /// participate. The en passant square is included only when an en passant
    /// capture is genuinely legal (a pinned capturer does not count), per the
    /// FIDE rule.
    pub fn repetition_key(&self) -> RepetitionKey {
        let en_passant = self.en_passant.filter(|_| {
            self.legal_moves()
                .iter()
                .any(|mv| mv.kind == MoveKind::EnPassant)
        });
        RepetitionKey {
            piece_bitboards: self.piece_bitboards,
            color_bitboards: self.color_bitboards,
            side_to_move: self.side_to_move,
            castling: self.castling,
            en_passant,
        }
    }
}

impl Default for Position {
    fn default() -> Position {
        Position::start()
    }
}

/// An opaque value that compares equal for positions that count as repetitions
/// of one another. Produced by [`Position::repetition_key`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RepetitionKey {
    piece_bitboards: [Bitboard; PieceKind::COUNT],
    color_bitboards: [Bitboard; Color::COUNT],
    side_to_move: Color,
    castling: CastlingRights,
    en_passant: Option<Square>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::castling::CastleSide;

    fn find(position: &Position, from: Square, to: Square) -> Move {
        position
            .find_move(from, to, None)
            .unwrap_or_else(|| panic!("{from}{to} should be legal"))
    }

    #[test]
    fn the_starting_position_is_set_up_correctly() {
        let position = Position::start();
        assert_eq!(position.side_to_move(), Color::White);
        assert_eq!(position.occupied().count(), 32);
        assert_eq!(
            position.piece_at(Square::E1),
            Some(Piece::new(Color::White, PieceKind::King))
        );
        assert_eq!(
            position.piece_at(Square::D8),
            Some(Piece::new(Color::Black, PieceKind::Queen))
        );
        assert_eq!(position.piece_at(Square::E4), None);
        assert!(!position.in_check());
    }

    #[test]
    fn making_a_move_updates_the_board_and_clocks() {
        let position = Position::start();
        let after = position.make(find(&position, Square::G1, Square::F3));
        assert_eq!(after.side_to_move(), Color::Black);
        assert_eq!(
            after.piece_at(Square::F3),
            Some(Piece::new(Color::White, PieceKind::Knight))
        );
        assert_eq!(after.piece_at(Square::G1), None);
        assert_eq!(after.halfmove_clock(), 1);
        assert_eq!(after.fullmove_number(), 1);

        let after = after.make(find(&after, Square::E7, Square::E5));
        assert_eq!(after.halfmove_clock(), 0); // pawn move resets the clock
        assert_eq!(after.fullmove_number(), 2); // black moved
    }

    #[test]
    fn en_passant_is_only_recorded_when_capturable() {
        let position = Position::start();
        // 1. e4: no black pawn can capture on e3.
        let after = position.make(find(&position, Square::E2, Square::E4));
        assert_eq!(after.en_passant(), None);

        // 1… d5 2. e5 f5: now e5xf6 en passant is available.
        let after = after.make(find(&after, Square::D7, Square::D5));
        let after = after.make(find(&after, Square::E4, Square::E5));
        let after = after.make(find(&after, Square::F7, Square::F5));
        assert_eq!(after.en_passant(), Some(Square::F6));

        // The en passant capture removes the pawn from f5, not f6.
        let capture = after
            .find_move(Square::E5, Square::F6, None)
            .expect("en passant should be legal");
        assert_eq!(capture.kind, MoveKind::EnPassant);
        let after = after.make(capture);
        assert_eq!(after.piece_at(Square::F5), None);
        assert_eq!(
            after.piece_at(Square::F6),
            Some(Piece::new(Color::White, PieceKind::Pawn))
        );
    }

    #[test]
    fn castling_moves_the_rook_too() {
        let position: Position = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1".parse().unwrap();
        let castled = position.make(find(&position, Square::E1, Square::G1));
        assert_eq!(
            castled.piece_at(Square::G1),
            Some(Piece::new(Color::White, PieceKind::King))
        );
        assert_eq!(
            castled.piece_at(Square::F1),
            Some(Piece::new(Color::White, PieceKind::Rook))
        );
        assert_eq!(castled.piece_at(Square::H1), None);
        assert!(!castled
            .castling()
            .allows(Color::White, CastleSide::Kingside));
        assert!(!castled
            .castling()
            .allows(Color::White, CastleSide::Queenside));
        assert!(castled
            .castling()
            .allows(Color::Black, CastleSide::Kingside));
    }

    #[test]
    fn capturing_a_rook_revokes_the_matching_right() {
        let position: Position = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1".parse().unwrap();
        let after = position.make(find(&position, Square::A1, Square::A8));
        // White moved the a1 rook, Black lost the a8 rook: both queenside
        // rights are gone, both kingside rights survive.
        assert!(!after.castling().allows(Color::White, CastleSide::Queenside));
        assert!(!after.castling().allows(Color::Black, CastleSide::Queenside));
        assert!(after.castling().allows(Color::White, CastleSide::Kingside));
        assert!(after.castling().allows(Color::Black, CastleSide::Kingside));
    }

    #[test]
    fn promotion_replaces_the_pawn() {
        let position: Position = "8/P6k/8/8/8/8/8/K7 w - - 0 1".parse().unwrap();
        let promote = position
            .find_move(Square::A7, Square::A8, Some(PieceKind::Queen))
            .expect("promotion should be legal");
        let after = position.make(promote);
        assert_eq!(
            after.piece_at(Square::A8),
            Some(Piece::new(Color::White, PieceKind::Queen))
        );
        assert_eq!(after.pieces(Color::White, PieceKind::Pawn), Bitboard::EMPTY);
    }
}
