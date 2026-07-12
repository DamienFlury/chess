//! # chess-core
//!
//! A dependency-free implementation of the rules of chess, built on
//! [bitboards](https://www.chessprogramming.org/Bitboards).
//!
//! This crate deliberately stops at the rule book: it can tell you what moves
//! are legal, apply them, and recognise every way a game can end — but it has
//! no opinion about which move is *good*. It is written to be read; where a
//! search engine would trade clarity for speed, this crate keeps the clear
//! version and points at the fast one in a comment.
//!
//! ## Tour
//!
//! | Module | What lives there |
//! |---|---|
//! | [`square`] | [`File`], [`Rank`], [`Square`] and the board geometry |
//! | [`bitboard`] | [`Bitboard`], a set of squares in one `u64` |
//! | [`piece`] | [`Color`], [`PieceKind`], [`Piece`] |
//! | [`castling`] | [`CastleSide`], [`CastlingRights`] |
//! | [`attacks`] | attack tables: which squares does a piece attack? |
//! | [`moves`] | [`Move`] and [`MoveKind`] |
//! | [`position`] | [`Position`]: a snapshot, and how a move transforms it |
//! | [`movegen`] | legal move generation (`Position::legal_moves`) |
//! | [`fen`] | reading and writing FEN records |
//! | [`san`] | reading and writing Standard Algebraic Notation |
//! | [`game`] | [`Game`]: move history, repetition, and game-over detection |
//! | [`perft`] | the standard move-generation correctness test |
//!
//! ## Example
//!
//! ```
//! use chess_core::{Game, GameStatus};
//!
//! let mut game = Game::new();
//! for san in ["f3", "e5", "g4", "Qh4"] {
//!     let mv = game.position().parse_san(san).expect("legal move");
//!     game.play(mv).expect("game in progress");
//! }
//! assert!(matches!(game.status(), GameStatus::Checkmate { .. }));
//! ```

#![warn(missing_docs)]

pub mod attacks;
pub mod bitboard;
pub mod castling;
pub mod fen;
pub mod game;
pub mod movegen;
pub mod moves;
pub mod perft;
pub mod piece;
pub mod position;
pub mod san;
pub mod square;

pub use bitboard::Bitboard;
pub use castling::{CastleSide, CastlingRights};
pub use fen::{FenError, STARTING_FEN};
pub use game::{DrawReason, Game, GameStatus, PlayError};
pub use moves::{Move, MoveKind};
pub use piece::{Color, Piece, PieceKind};
pub use position::Position;
pub use square::{File, Rank, Square};
