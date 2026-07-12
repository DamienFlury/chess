//! Legal move generation.
//!
//! # Pseudo-legal, then filter
//!
//! Move generation happens in two stages:
//!
//! 1. Generate every *pseudo-legal* move — moves that obey how each piece
//!    travels, but may leave the mover's own king in check (a pinned piece
//!    wandering off, or a king stepping onto a defended square).
//! 2. Play each candidate on a scratch copy of the position and keep it only
//!    if the mover's king is not attacked afterwards.
//!
//! The filter step is what makes correctness easy: "does this move leave my
//! king in check?" is asked *after* the move has been made, so en passant
//! discoveries, pinned pieces, and king walks all fall out of one rule
//! instead of needing special cases. Engines chasing raw speed generate
//! strictly-legal moves directly using pin and check masks; that is a
//! worthwhile optimisation only once a search tree is on top.
//!
//! Castling is the exception where legality is checked up front, because its
//! rules constrain *intermediate* squares (the king may not castle out of,
//! through, or into check), which the generic filter cannot see.

use crate::attacks;
use crate::castling::CastleSide;
use crate::moves::{Move, MoveKind};
use crate::piece::PieceKind;
use crate::position::Position;
use crate::square::{File, Rank, Square};

impl Position {
    /// Every legal move in this position.
    ///
    /// An empty result means the game is over: checkmate if the side to move
    /// is in check, stalemate otherwise.
    pub fn legal_moves(&self) -> Vec<Move> {
        let mut moves = Vec::with_capacity(64);
        self.generate_pawn_moves(&mut moves);
        self.generate_piece_moves(&mut moves);
        self.generate_castling_moves(&mut moves);
        moves.retain(|&mv| self.leaves_king_safe(mv));
        moves
    }

    /// The legal move with the given endpoints, if there is one.
    ///
    /// This is the natural entry point for user interfaces: a click or a
    /// coordinate string gives `from` and `to`, and the position knows which
    /// move that is. `promotion` disambiguates the four possible promotions
    /// and must be `None` for everything else.
    pub fn find_move(
        &self,
        from: Square,
        to: Square,
        promotion: Option<PieceKind>,
    ) -> Option<Move> {
        self.legal_moves()
            .into_iter()
            .find(|mv| mv.from == from && mv.to == to && mv.promotion() == promotion)
    }

    /// Whether playing `mv` leaves the mover's own king out of check.
    fn leaves_king_safe(&self, mv: Move) -> bool {
        let us = self.side_to_move();
        let next = self.make(mv);
        !next.is_attacked(next.king_square(us), us.opponent())
    }

    /// Pawn moves: pushes, double pushes, captures, en passant, promotions.
    ///
    /// Pawns are the one piece whose moves and attacks differ, and the one
    /// piece that moves differently depending on rank, so they get their own
    /// generator. Each pawn is handled individually; a search engine would
    /// instead shift the whole pawn bitboard at once.
    fn generate_pawn_moves(&self, moves: &mut Vec<Move>) {
        let us = self.side_to_move();
        let them = us.opponent();
        let empty = !self.occupied();
        let enemy = self.occupied_by(them);

        for from in self.pieces(us, PieceKind::Pawn) {
            let ahead = from
                .offset(0, us.forward())
                .expect("pawns never stand on the back rank");

            // Single push, which is a promotion on the last rank …
            if empty.contains(ahead) {
                push_pawn_move(moves, from, ahead, false, us.promotion_rank());

                // … and a double push from the starting rank if both squares
                // ahead are free.
                if from.rank() == us.pawn_rank() {
                    let two_ahead = from
                        .offset(0, 2 * us.forward())
                        .expect("two squares ahead of a starting pawn is on the board");
                    if empty.contains(two_ahead) {
                        moves.push(Move {
                            from,
                            to: two_ahead,
                            kind: MoveKind::DoublePawnPush,
                        });
                    }
                }
            }

            // Diagonal captures.
            for to in attacks::pawn(us, from) & enemy {
                push_pawn_move(moves, from, to, true, us.promotion_rank());
            }
        }

        // En passant: the capturers are the pawns that attack the target
        // square, which — by the symmetry used everywhere in this engine —
        // are found by looking outward from the target with the *enemy's*
        // pawn attack pattern.
        if let Some(target) = self.en_passant() {
            for from in attacks::pawn(them, target) & self.pieces(us, PieceKind::Pawn) {
                moves.push(Move {
                    from,
                    to: target,
                    kind: MoveKind::EnPassant,
                });
            }
        }
    }

    /// Moves of the symmetric pieces: knight, bishop, rook, queen, king.
    ///
    /// These all follow the same recipe — look up the attacked squares, drop
    /// the ones holding our own pieces, and classify the rest as quiet moves
    /// or captures.
    fn generate_piece_moves(&self, moves: &mut Vec<Move>) {
        let us = self.side_to_move();
        let occupied = self.occupied();
        let ours = self.occupied_by(us);
        let enemy = self.occupied_by(us.opponent());

        for kind in [
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Rook,
            PieceKind::Queen,
            PieceKind::King,
        ] {
            for from in self.pieces(us, kind) {
                for to in attacks::piece(kind, from, occupied) & !ours {
                    let kind = if enemy.contains(to) {
                        MoveKind::Capture
                    } else {
                        MoveKind::Quiet
                    };
                    moves.push(Move { from, to, kind });
                }
            }
        }
    }

    /// Castling moves.
    ///
    /// Castling is legal when the right has not been spent, the squares
    /// between king and rook are empty, and none of the squares the king
    /// stands on or crosses — including where it starts and where it lands —
    /// is attacked. Note the asymmetry on the queenside: `b1` must be empty
    /// (the rook crosses it) but may be attacked (the king does not).
    fn generate_castling_moves(&self, moves: &mut Vec<Move>) {
        let us = self.side_to_move();
        let them = us.opponent();
        let rank = us.back_rank();
        let occupied = self.occupied();

        for side in CastleSide::ALL {
            if !self.castling().allows(us, side) {
                continue;
            }

            let king_from = Square::new(File::E, rank);
            let king_to = Square::new(side.king_target_file(), rank);
            let rook_from = Square::new(side.rook_file(), rank);

            let path_is_clear =
                between(king_from, rook_from).all(|square| !occupied.contains(square));
            let king_walk_is_safe =
                between_inclusive(king_from, king_to).all(|square| !self.is_attacked(square, them));

            if path_is_clear && king_walk_is_safe {
                moves.push(Move {
                    from: king_from,
                    to: king_to,
                    kind: MoveKind::Castle(side),
                });
            }
        }
    }
}

/// The squares strictly between two squares on the same rank.
fn between(a: Square, b: Square) -> impl Iterator<Item = Square> {
    let rank = a.rank();
    let (low, high) = if a.file() <= b.file() { (a, b) } else { (b, a) };
    (low.file().index() + 1..high.file().index())
        .map(move |file| Square::new(File::from_index(file), rank))
}

/// The squares from `a` to `b` on the same rank, both endpoints included.
fn between_inclusive(a: Square, b: Square) -> impl Iterator<Item = Square> {
    let rank = a.rank();
    let (low, high) = if a.file() <= b.file() { (a, b) } else { (b, a) };
    (low.file().index()..=high.file().index())
        .map(move |file| Square::new(File::from_index(file), rank))
}

/// Pushes a pawn move onto `moves`, expanding it into all four promotions if
/// it reaches the last rank.
fn push_pawn_move(
    moves: &mut Vec<Move>,
    from: Square,
    to: Square,
    capture: bool,
    promotion_rank: Rank,
) {
    if to.rank() == promotion_rank {
        for piece in PieceKind::PROMOTION_TARGETS {
            moves.push(Move {
                from,
                to,
                kind: MoveKind::Promotion { piece, capture },
            });
        }
    } else {
        let kind = if capture {
            MoveKind::Capture
        } else {
            MoveKind::Quiet
        };
        moves.push(Move { from, to, kind });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::Color;

    #[test]
    fn the_starting_position_has_twenty_moves() {
        assert_eq!(Position::start().legal_moves().len(), 20);
    }

    #[test]
    fn a_pinned_piece_may_not_expose_its_king() {
        // The white knight on d2 is pinned to the king by the rook on d8.
        let position: Position = "3r3k/8/8/8/8/8/3N4/3K4 w - - 0 1".parse().unwrap();
        let knight_moves: Vec<Move> = position
            .legal_moves()
            .into_iter()
            .filter(|mv| mv.from == Square::D2)
            .collect();
        assert!(knight_moves.is_empty());
    }

    #[test]
    fn check_must_be_answered() {
        // White king on e1 is checked by the rook on e8; only moves that
        // block, capture, or step away are legal.
        let position: Position = "4r2k/8/8/8/8/8/3P1P2/2B1K3 w - - 0 1".parse().unwrap();
        assert!(position.in_check());
        for mv in position.legal_moves() {
            let after = position.make(mv);
            assert!(!after.is_attacked(after.king_square(Color::White), Color::Black));
        }
    }

    #[test]
    fn castling_through_check_is_forbidden() {
        // The black rook on f8 attacks f1, which the king would cross.
        let position: Position = "k4r2/8/8/8/8/8/8/4K2R w K - 0 1".parse().unwrap();
        assert!(position.find_move(Square::E1, Square::G1, None).is_none());

        // With the rook on a harmless file, castling works again.
        let position: Position = "k6r/8/8/8/8/8/8/4K2R w K - 0 1".parse().unwrap();
        let castle = position.find_move(Square::E1, Square::G1, None);
        assert_eq!(
            castle.map(|mv| mv.kind),
            Some(MoveKind::Castle(CastleSide::Kingside))
        );
    }

    #[test]
    fn queenside_castling_only_needs_the_king_path_safe() {
        // b1 is attacked by the rook on b8, but the king never crosses b1.
        let position: Position = "1r2k3/8/8/8/8/8/8/R3K3 w Q - 0 1".parse().unwrap();
        assert!(position.find_move(Square::E1, Square::C1, None).is_some());
    }

    #[test]
    fn promotions_come_in_four_flavours() {
        let position: Position = "8/P6k/8/8/8/8/8/K7 w - - 0 1".parse().unwrap();
        let promotions: Vec<Move> = position
            .legal_moves()
            .into_iter()
            .filter(|mv| mv.from == Square::A7)
            .collect();
        assert_eq!(promotions.len(), 4);
        assert!(promotions.iter().all(|mv| mv.promotion().is_some()));
    }
}
