// Builds book.bin from the Lichess evaluations (nnue_data.txt.gz).
//   rustc-1.97 --edition 2021 -C opt-level=3 tools/book.rs -o /tmp/book
//   zcat nnue_data.txt.gz | /tmp/book book.bin [checks.txt] [seconds]
// Engine verdicts are cached in checks.txt; rerun until it prints "done".
#![allow(dead_code)]
include!("../engine_core.rs");
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::cmp::Reverse;
use std::io::{BufRead, Write};

const CAP: usize = 90_000;

fn legal(b: &Board) -> Vec<(Move, Board)> {
    let mut l = List::new(); b.pseudo(&mut l);
    l.m[..l.n].iter().map(|&m| (m, b.make(m))).filter(|(_, n)| !n.attacked(n.bb[b.side][5].trailing_zeros() as usize, n.side)).collect()
}
fn uci(b: &Board, s: &str) -> Option<u16> {
    let s = s.as_bytes();
    if s.len() < 4 { return None; }
    let sq = |i: usize| (s[i + 1] - b'1') * 8 + (s[i] - b'a');
    let (from, mut to) = (sq(0), sq(2));
    // Lichess writes castling as "king takes rook"
    if b.sq[from as usize] == 5 && (from % 8).abs_diff(to % 8) > 1 { to = from / 8 * 8 + if to > from { 6 } else { 2 }; }
    let promo = s.get(4).map_or(0, |c| "pnbrq".find(*c as char).unwrap_or(0) as u8);
    Some(pack(Move { from, to, promo }))
}
fn search_score(b: &Board, ms: f64) -> (u16, i32) {
    let mut e = Search::new();
    e.end = unsafe { now() } + ms;
    let (mut mv, mut score) = (0, 0);
    for d in 1..=40 {
        let s = e.negamax(b, d, -MATE, MATE, 0, false);
        if e.stop { break; }
        (mv, score) = (e.best, s);
    }
    (mv, score)
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (out, cache) = (&args[1], args.get(2).cloned().unwrap_or("checks.txt".into()));
    let secs: u64 = args.get(3).and_then(|x| x.parse().ok()).unwrap_or(u64::MAX);
    let start = std::time::Instant::now();
    // position -> (white centipawns, best move)
    let mut db: HashMap<u64, (i16, u16)> = HashMap::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut p = line.trim_end().split('\t');
        let (Some(fen), Some(cp), Some(mv)) = (p.next(), p.next(), p.next()) else { continue };
        if fen.split(' ').next().unwrap().bytes().filter(u8::is_ascii_alphabetic).count() < 22 { continue; }
        let Some(b) = Board::from_fen(fen) else { continue };
        let Some(m) = uci(&b, mv) else { continue };
        db.insert(book_key(&b), (cp.parse::<i32>().unwrap_or(0).clamp(-3000, 3000) as i16, m));
    }
    eprintln!("positions loaded: {}", db.len());
    let mut checks: HashMap<u64, bool> = std::fs::read_to_string(&cache).unwrap_or_default().lines()
        .filter_map(|l| { let (k, v) = l.split_once(' ')?; Some((k.parse().ok()?, v == "1")) }).collect();
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(&cache).unwrap();

    let root = Board::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap();
    // cheapest lines first; a node is (cost, order, bot's colour, board)
    let mut boards = vec![(root, 0usize), (root, 1)];
    let mut heap: BinaryHeap<Reverse<(u32, usize)>> = [Reverse((0, 0)), Reverse((0, 1))].into();
    let (mut seen, mut book) = (HashSet::new(), HashMap::<u64, u16>::new());
    let (mut suspicious, mut rejected) = (0, 0);
    let view = |cp: i16, side: usize| if side == 0 { cp as i32 } else { -(cp as i32) };
    while let Some(Reverse((cost, i))) = heap.pop() {
        if book.len() >= CAP { break; }
        let (b, bot) = boards[i];
        let k = book_key(&b);
        if !seen.insert((k, bot)) { continue; }
        let Some(&(cp, mv)) = db.get(&k) else { continue };
        if b.side == bot {
            let Some((_, n)) = legal(&b).into_iter().find(|(m, _)| pack(*m) == mv) else { continue };
            let child = db.get(&book_key(&n)).map(|c| view(c.0, b.side));
            // suspicious: the database cannot confirm the move, or the reply position is worse
            if child.map_or(true, |v| view(cp, b.side) - v > 40) && !book.contains_key(&k) {
                suspicious += 1;
                let ok = match checks.get(&k) {
                    Some(&v) => v,
                    None => {
                        if start.elapsed().as_secs() >= secs { println!("not finished: book {} checks {}", book.len(), checks.len()); return; }
                        let (best, s) = search_score(&b, 40.0);
                        let ok = best == mv || s - -search_score(&n, 40.0).1 <= 70;
                        writeln!(log, "{k} {}", ok as u8).unwrap();
                        checks.insert(k, ok);
                        ok
                    }
                };
                if !ok { rejected += 1; continue; }
            }
            book.insert(k, mv);
            heap.push(Reverse((cost, boards.len()))); boards.push((n, bot));
        } else {
            for (_, n) in legal(&b) {
                let Some(c) = db.get(&book_key(&n)) else { continue };
                let loss = (view(cp, b.side) - view(c.0, b.side)).max(0);
                if loss > 120 { continue; }
                heap.push(Reverse((cost + 30 + loss as u32, boards.len()))); boards.push((n, bot));
            }
        }
    }
    let mut v: Vec<u64> = book.iter().map(|(&k, &m)| k & !0xffff | m as u64).collect();
    v.sort();
    std::fs::write(out, v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    println!("done: book {} suspicious {suspicious} rejected {rejected}", v.len());
}
