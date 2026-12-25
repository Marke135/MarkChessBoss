#[path = "engine_core.rs"] mod core;
fn main() {
    let t = std::time::Instant::now();
    let mut total = 0;
    for (fen, d, want) in [
        ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 5, 4865609u64),
        ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 4, 4085603),
        ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 5, 674624),
        ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 4, 422333),
    ] {
        let n = core::Board::from_fen(fen).unwrap().perft(d);
        total += n;
        println!("depth {d}: {n} {}", if n == want { "OK" } else { "FAIL" });
    }
    println!("{:.1} M nodes/s", total as f64 / t.elapsed().as_secs_f64() / 1e6);
}
