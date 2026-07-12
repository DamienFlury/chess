//! A point-and-click chess board built with Dioxus.
//!
//! All chess knowledge lives in `chess-core`; this crate only turns clicks
//! into moves and positions into pixels. The state model is three signals:
//!
//! * `game` — the [`Game`] itself, the single source of truth;
//! * `selected` — the square whose piece the player has picked up, if any;
//! * `pending_promotion` — a move awaiting a piece choice from the
//!   promotion dialog.

use chess_core::{Color, Game, GameStatus, Move, Piece, PieceKind, Square};
use dioxus::prelude::*;

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let game = use_signal(Game::new);
    let selected = use_signal(|| None::<Square>);
    let pending_promotion = use_signal(|| None::<(Square, Square)>);
    let flipped = use_signal(|| false);

    rsx! {
        style { {include_str!("../assets/style.css")} }
        div { class: "app",
            Board {
                game,
                selected,
                pending_promotion,
                flipped,
            }
            SidePanel {
                game,
                selected,
                pending_promotion,
                flipped,
            }
        }
    }
}

/// The board: an 8×8 grid of clickable squares plus the promotion dialog.
#[component]
fn Board(
    game: Signal<Game>,
    selected: Signal<Option<Square>>,
    pending_promotion: Signal<Option<(Square, Square)>>,
    flipped: Signal<bool>,
) -> Element {
    let position = *game.read().position();
    let last_move = game.read().moves().last().copied();

    // Everything the selected piece can do, for the move hints.
    let moves_from_selected: Vec<Move> = match selected() {
        Some(from) => position
            .legal_moves()
            .into_iter()
            .filter(|mv| mv.from == from)
            .collect(),
        None => Vec::new(),
    };

    // The king to mark with the check halo, if any.
    let checked_king = position
        .in_check()
        .then(|| position.king_square(position.side_to_move()));

    let click = move |square: Square| {
        if pending_promotion.read().is_some() {
            return; // the dialog is modal; finish or cancel it first
        }
        let position = *game.read().position();

        // Second click: try to move the selected piece there.
        if let Some(from) = selected() {
            let candidates: Vec<Move> = position
                .legal_moves()
                .into_iter()
                .filter(|mv| mv.from == from && mv.to == square)
                .collect();
            match candidates.first() {
                Some(mv) if mv.promotion().is_some() => {
                    // Four moves differ only in the promotion piece;
                    // let the player pick before playing anything.
                    pending_promotion.set(Some((from, square)));
                    return;
                }
                Some(&mv) => {
                    let _ = game.write().play(mv);
                    selected.set(None);
                    return;
                }
                None => {}
            }
        }

        // First click (or a re-click): select one of our pieces.
        let ours = position
            .piece_at(square)
            .is_some_and(|piece| piece.color == position.side_to_move());
        selected.set((ours && selected() != Some(square)).then_some(square));
    };

    // Build the 64 squares in display order, top-left first.
    let rows: Vec<Vec<Square>> = display_rows(flipped());

    rsx! {
        div { class: "board-area",
            div { class: "board",
                for row in rows {
                    for square in row {
                        SquareView {
                            square,
                            piece: position.piece_at(square),
                            selected: selected() == Some(square),
                            move_hint: moves_from_selected.iter().any(|mv| mv.to == square),
                            capture_hint: moves_from_selected
                                .iter()
                                .any(|mv| mv.to == square && mv.is_capture()),
                            last_move: last_move
                                .is_some_and(|mv| mv.from == square || mv.to == square),
                            checked: checked_king == Some(square),
                            flipped: flipped(),
                            on_click: click,
                        }
                    }
                }
            }
            if let Some((from, to)) = pending_promotion() {
                PromotionDialog { game, pending_promotion, from, to }
            }
        }
    }
}

/// One square of the board.
#[component]
fn SquareView(
    square: Square,
    piece: Option<Piece>,
    selected: bool,
    move_hint: bool,
    capture_hint: bool,
    last_move: bool,
    checked: bool,
    flipped: bool,
    on_click: EventHandler<Square>,
) -> Element {
    let shade = if (square.file().index() + square.rank().index()) % 2 == 1 {
        "light"
    } else {
        "dark"
    };

    // Board-edge coordinate labels, lichess style: rank digits down the left
    // display column, file letters along the bottom display row.
    let (left_file, bottom_rank) = if flipped {
        (chess_core::File::H, chess_core::Rank::R8)
    } else {
        (chess_core::File::A, chess_core::Rank::R1)
    };

    rsx! {
        div {
            class: "square {shade}",
            class: if selected { "selected" },
            class: if last_move { "last-move" },
            class: if checked { "checked" },
            onclick: move |_| on_click.call(square),
            if square.file() == left_file {
                span { class: "coord rank-coord", {square.rank().digit().to_string()} }
            }
            if square.rank() == bottom_rank {
                span { class: "coord file-coord", {square.file().letter().to_string()} }
            }
            if let Some(piece) = piece {
                span {
                    class: if piece.color == Color::White { "piece white" } else { "piece black" },
                    {glyph(piece).to_string()}
                }
            }
            if capture_hint {
                div { class: "hint capture" }
            } else if move_hint {
                div { class: "hint" }
            }
        }
    }
}

/// The modal dialog asking which piece a pawn should become.
#[component]
fn PromotionDialog(
    game: Signal<Game>,
    pending_promotion: Signal<Option<(Square, Square)>>,
    from: Square,
    to: Square,
) -> Element {
    let color = game.read().position().side_to_move();

    rsx! {
        div {
            class: "overlay",
            // Clicking outside the dialog cancels the promotion.
            onclick: move |_| pending_promotion.set(None),
            div { class: "promotion-dialog",
                for kind in PieceKind::PROMOTION_TARGETS.into_iter().rev() {
                    button {
                        class: "promotion-choice",
                        onclick: move |event| {
                            event.stop_propagation();
                            let mv = game
                                .read()
                                .position()
                                .find_move(from, to, Some(kind))
                                .expect("the pending promotion is legal");
                            let _ = game.write().play(mv);
                            pending_promotion.set(None);
                        },
                        span {
                            class: if color == Color::White { "piece white" } else { "piece black" },
                            {glyph(Piece::new(color, kind)).to_string()}
                        }
                    }
                }
            }
        }
    }
}

/// Status line, move list, and game controls.
#[component]
fn SidePanel(
    game: Signal<Game>,
    selected: Signal<Option<Square>>,
    pending_promotion: Signal<Option<(Square, Square)>>,
    flipped: Signal<bool>,
) -> Element {
    let mut reset_transient_state = move || {
        selected.set(None);
        pending_promotion.set(None);
    };

    // The move list as (move number, White's SAN, Black's SAN if played).
    let rounds = san_rounds(&game.read());

    rsx! {
        div { class: "side-panel",
            h1 { "Chess" }
            p { class: "status", {status_text(&game.read())} }
            div { class: "move-list",
                for (number, white, black) in rounds {
                    div { class: "round",
                        span { class: "round-number", "{number}." }
                        span { class: "round-move", "{white}" }
                        span { class: "round-move", {black.unwrap_or_default()} }
                    }
                }
            }
            div { class: "controls",
                button {
                    onclick: move |_| {
                        reset_transient_state();
                        game.set(Game::new());
                    },
                    "New game"
                }
                button {
                    onclick: move |_| {
                        reset_transient_state();
                        game.write().undo();
                    },
                    "Undo"
                }
                button {
                    onclick: move |_| {
                        reset_transient_state();
                        flipped.toggle();
                    },
                    "Flip board"
                }
            }
        }
    }
}

/// The squares of the board in display order: `flipped` puts h1, not a8, at
/// the top left, showing the board from Black's seat.
fn display_rows(flipped: bool) -> Vec<Vec<Square>> {
    let mut rows: Vec<Vec<Square>> = chess_core::Rank::ALL
        .iter()
        .rev()
        .map(|&rank| {
            chess_core::File::ALL
                .into_iter()
                .map(|file| Square::new(file, rank))
                .collect()
        })
        .collect();
    if flipped {
        rows.reverse();
        for row in &mut rows {
            row.reverse();
        }
    }
    rows
}

/// A one-line description of where the game stands.
fn status_text(game: &Game) -> String {
    match game.status() {
        GameStatus::InProgress => {
            let side = game.position().side_to_move();
            if game.position().in_check() {
                format!("{side} to move — check!")
            } else {
                format!("{side} to move")
            }
        }
        GameStatus::Checkmate { winner } => format!("Checkmate — {winner} wins"),
        GameStatus::Draw(reason) => format!("Draw by {reason}"),
    }
}

/// The game so far as full-move rounds: `(number, White's move, Black's)`.
fn san_rounds(game: &Game) -> Vec<(u32, String, Option<String>)> {
    let mut rounds: Vec<(u32, String, Option<String>)> = Vec::new();
    for (position, mv) in game.history() {
        let san = position.to_san(mv);
        match position.side_to_move() {
            Color::White => rounds.push((position.fullmove_number(), san, None)),
            // A game loaded from FEN can start with a Black move.
            Color::Black => match rounds.last_mut() {
                Some(last) if last.2.is_none() => last.2 = Some(san),
                _ => rounds.push((position.fullmove_number(), "…".to_string(), Some(san))),
            },
        }
    }
    rounds
}

/// Every piece is drawn with the *filled* glyph set and coloured with CSS —
/// the outlined "white" codepoints (♘) look thin and inconsistent next to
/// the filled ones at large sizes.
fn glyph(piece: Piece) -> char {
    Piece::new(Color::Black, piece.kind).unicode_symbol()
}
