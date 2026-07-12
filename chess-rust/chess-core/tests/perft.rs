//! The standard perft suite, with node counts from the Chess Programming
//! Wiki's "Perft Results" page. Each position is chosen to stress specific
//! rules: Kiwipete is dense with castling and pins, position 3 with en
//! passant discoveries, positions 4 and 5 with promotions and underpromotion
//! checks.
//!
//! Depths here keep the default `cargo test` run fast (a few seconds). The
//! `#[ignore]`d deep checks run with `cargo test -- --ignored`.

use chess_core::perft::perft;
use chess_core::{Position, STARTING_FEN};

fn assert_perft(fen: &str, expected: &[u64]) {
    let position = Position::from_fen(fen).expect("test FENs are valid");
    for (depth, &nodes) in expected.iter().enumerate() {
        let depth = depth as u32 + 1;
        assert_eq!(perft(&position, depth), nodes, "perft({depth}) of {fen}");
    }
}

#[test]
fn starting_position() {
    assert_perft(STARTING_FEN, &[20, 400, 8_902, 197_281, 4_865_609]);
}

#[test]
fn kiwipete() {
    assert_perft(
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -",
        &[48, 2_039, 97_862, 4_085_603],
    );
}

#[test]
fn position_3_en_passant_pins() {
    assert_perft(
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -",
        &[14, 191, 2_812, 43_238, 674_624],
    );
}

#[test]
fn position_4_promotions() {
    assert_perft(
        "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        &[6, 264, 9_467, 422_333],
    );
}

#[test]
fn position_4_mirrored() {
    assert_perft(
        "r2q1rk1/pP1p2pp/Q4n2/bbp1p3/Np6/1B3NBn/pPPP1PPP/R3K2R b KQ - 0 1",
        &[6, 264, 9_467, 422_333],
    );
}

#[test]
fn position_5_castling_and_checks() {
    assert_perft(
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        &[44, 1_486, 62_379, 2_103_487],
    );
}

#[test]
fn position_6_middlegame() {
    assert_perft(
        "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        &[46, 2_079, 89_890, 3_894_594],
    );
}

#[test]
#[ignore = "slow; run with cargo test -- --ignored"]
fn deep_perft() {
    assert_perft(
        STARTING_FEN,
        &[20, 400, 8_902, 197_281, 4_865_609, 119_060_324],
    );
    assert_perft(
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -",
        &[48, 2_039, 97_862, 4_085_603, 193_690_690],
    );
}
