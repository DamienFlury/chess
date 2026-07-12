//! A two-player chess game for the terminal.
//!
//! Moves are entered in algebraic notation (`e4`, `Nf3`, `O-O`, `e8=Q`) or
//! as coordinates (`e2e4`, `e7e8q`). Type `help` at the prompt for the
//! command list.

mod board;

use std::io::{self, BufRead, Write};

use chess_core::{Color, Game, GameStatus, Position};

fn main() {
    println!("chess-cli — two players, one terminal. Type 'help' for commands.");

    let mut game = Game::new();
    print_board(&game);

    let stdin = io::stdin();
    prompt(&game);
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let input = line.trim();

        match input {
            "" => {}
            "quit" | "exit" => return,
            "help" => print_help(),
            "board" => print_board(&game),
            "new" => {
                game = Game::new();
                print_board(&game);
            }
            "undo" => match game.undo() {
                Some(mv) => {
                    println!("Took back {mv}.");
                    print_board(&game);
                }
                None => println!("Nothing to take back."),
            },
            "moves" => print_legal_moves(game.position()),
            "fen" => println!("{}", game.position().to_fen()),
            "history" => print_history(&game),
            _ if input.starts_with("fen ") => match Game::from_fen(&input[4..]) {
                Ok(loaded) => {
                    game = loaded;
                    print_board(&game);
                }
                Err(error) => println!("Invalid FEN: {error}."),
            },
            _ => try_move(&mut game, input),
        }
        prompt(&game);
    }
}

/// Parses `input` as a move and plays it, reporting anything noteworthy.
fn try_move(game: &mut Game, input: &str) {
    if game.status() != GameStatus::InProgress {
        println!("The game is over — type 'new' for a rematch or 'undo' to resume.");
        return;
    }
    let Some(mv) = game.position().parse_move(input) else {
        println!("'{input}' is not a legal move here (or a command; try 'help').");
        return;
    };

    let san = game.position().to_san(mv);
    game.play(mv).expect("parse_move only returns legal moves");
    println!("Played {san}.");
    print_board(game);

    match game.status() {
        GameStatus::InProgress => {
            if game.position().in_check() {
                println!("{} is in check!", game.position().side_to_move());
            }
        }
        GameStatus::Checkmate { winner } => println!("Checkmate — {winner} wins!"),
        GameStatus::Draw(reason) => println!("Draw by {reason}."),
    }
}

fn prompt(game: &Game) {
    print!("{}> ", game.position().side_to_move());
    io::stdout().flush().expect("stdout is writable");
}

fn print_board(game: &Game) {
    println!(
        "{}",
        board::render(game.position(), game.moves().last().copied())
    );
}

fn print_legal_moves(position: &Position) {
    let mut sans: Vec<String> = position
        .legal_moves()
        .into_iter()
        .map(|mv| position.to_san(mv))
        .collect();
    sans.sort();
    println!("{} legal moves: {}", sans.len(), sans.join(" "));
}

/// Prints the game so far as numbered SAN pairs: `1. e4 e5 2. Nf3 …`.
fn print_history(game: &Game) {
    if game.moves().is_empty() {
        println!("No moves played yet.");
        return;
    }
    let mut text = String::new();
    for (position, mv) in game.history() {
        if position.side_to_move() == Color::White {
            text.push_str(&format!("{}. ", position.fullmove_number()));
        }
        text.push_str(&position.to_san(mv));
        text.push(' ');
    }
    println!("{}", text.trim_end());
}

fn print_help() {
    println!(
        "\
Enter a move in algebraic notation (e4, Nf3, O-O, exd5, e8=Q)
or as coordinates (e2e4, e7e8q). Other commands:

  moves      list every legal move
  board      redraw the board
  history    show the moves played so far
  fen        print the current position as FEN
  fen <FEN>  load a position from FEN
  undo       take back the last half-move
  new        start a fresh game
  quit       leave"
    );
}
