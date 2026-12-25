// The same engine with the book against itself without it, from the start position.
//   rustc-1.97 --edition 2021 -C opt-level=3 tools/book_match.rs -o /tmp/bm && /tmp/bm <first_pair> <seconds> <ms per move>
// The side without the book picks its first two moves at random among good ones, so games differ.
#![allow(dead_code)]
include!("../engine_core.rs");

fn legal(b: &Board) -> Vec<(Move, Board)> {
    let mut l = List::new(); b.pseudo(&mut l);
    l.m[..l.n].iter().map(|&m| (m, b.make(m))).filter(|(_, n)| !n.attacked(n.bb[b.side][5].trailing_zeros() as usize, n.side)).collect()
}
fn fen(b: &Board) -> String {
    let mut s = String::new();
    for r in (0..8).rev() {
        let mut gap = 0;
        for f in 0..8 {
            let sq = r * 8 + f;
            let p = b.sq[sq];
            if p == 6 { gap += 1; continue; }
            if gap > 0 { s += &gap.to_string(); gap = 0; }
            let c = b"pnbrqk"[p as usize] as char;
            s.push(if b.bb[0][p as usize] >> sq & 1 == 1 { c.to_ascii_uppercase() } else { c });
        }
        if gap > 0 { s += &gap.to_string(); }
        if r > 0 { s.push('/'); }
    }
    let castle: String = "KQkq".chars().enumerate().filter(|(i, _)| b.castle >> i & 1 == 1).map(|x| x.1).collect();
    let ep = if b.ep < 64 { format!("{}{}", (b'a' + b.ep % 8) as char, b.ep / 8 + 1) } else { "-".into() };
    format!("{s} {} {} {ep} {} 1", ["w", "b"][b.side], if castle.is_empty() { "-" } else { &castle }, b.half)
}
fn think(engine: &mut Option<Search>, hist: &[Board], book: bool, ms: f64) -> (u16, i32, i32) {
    let text = format!("{}{}", if book { "" } else { "0|" }, hist[hist.len().saturating_sub(100)..].iter().map(fen).collect::<Vec<_>>().join(";"));
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), buffer(), text.len());
        std::mem::swap(&mut *std::ptr::addr_of_mut!(ENGINE), engine);
        let m = search(text.len(), ms) as u16;
        std::mem::swap(&mut *std::ptr::addr_of_mut!(ENGINE), engine);
        (m, info(1), info(0))
    }
}
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (mut pair, secs, ms) = (a[0], a[1], a[2] as f64);
    let t = std::time::Instant::now();
    let (mut w, mut d, mut l, mut book_moves, mut games) = (0, 0, 0, 0, 0);
    let mut openings = std::collections::HashSet::new();
    while t.elapsed().as_secs() < secs {
        for book_white in [true, false] {
            let mut hist = vec![Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap()];
            let mut engines = [None, None];
            let mut seed = pair.wrapping_mul(0x9E3779B97F4A7C15) | 1;
            let (mut plain_moves, mut streak, mut line) = (0, 0i32, Vec::new());
            let score: i32 = loop {   // from the book side: 1, 0, -1
                let b = *hist.last().unwrap();
                let moves = legal(&b);
                let book_turn = (b.side == 0) == book_white;
                if moves.is_empty() {
                    if !b.attacked(b.bb[b.side][5].trailing_zeros() as usize, b.side ^ 1) { break 0; }
                    break if book_turn { -1 } else { 1 };
                }
                if dead(&b) || b.half >= 100 || hist.len() > 300 || hist.iter().filter(|x| key(x) == key(&b)).count() >= 3 { break 0; }
                let mv;
                if !book_turn && plain_moves < 2 {
                    plain_moves += 1;
                    let scored: Vec<(u16, i32)> = moves.iter().map(|(m, n)| { let h = [b, *n]; (pack(*m), -think(&mut None, &h, false, 30.0).1) }).collect();
                    let top = scored.iter().map(|x| x.1).max().unwrap();
                    let good: Vec<u16> = scored.iter().filter(|x| x.1 >= top - 35).map(|x| x.0).collect();
                    seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
                    mv = good[(seed % good.len() as u64) as usize];
                } else {
                    let (m, s, depth) = think(&mut engines[book_turn as usize], &hist, book_turn, ms);
                    mv = m;
                    if book_turn && depth == 0 && book_move(&b).is_some() { book_moves += 1; }
                    else {
                        let white = if b.side == 0 { s } else { -s };
                        streak = if white > 800 { streak.max(0) + 1 } else if white < -800 { streak.min(0) - 1 } else { 0 };
                    }
                }
                hist.push(moves.iter().find(|(m, _)| pack(*m) == mv).unwrap().1);
                if line.len() < 8 { line.push(mv); }
                if streak.abs() >= 8 { break if (streak > 0) == book_white { 1 } else { -1 }; }
            };
            openings.insert(line);
            games += 1;
            match score { 1 => w += 1, 0 => d += 1, _ => l += 1 }
        }
        pair += 1;
    }
    println!("book: +{w} ={d} -{l}  next_pair={pair}  book moves/game {:.1}  different openings {}/{games}", book_moves as f64 / games as f64, openings.len());
}
