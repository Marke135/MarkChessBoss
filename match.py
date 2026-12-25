import subprocess,sys,pathlib,re
# builds two engine versions into one binary:  python3 tools/match.py <old_dir> <new_dir>
# each dir holds engine_core.rs search.rs tables.rs (net.bin). Then play, in chunks under 300 s:
#   timeout 290 /tmp/matchbin <first_opening> <seconds, e.g. 260> <ms per move, e.g. 50>
def mod(name,d):
    t=pathlib.Path(f'/tmp/{name}');t.mkdir(exist_ok=True)
    for f in [x for x in ['engine_core.rs','search.rs','tables.rs','net.bin','book.bin'] if pathlib.Path(d,x).exists()]:
        (t/f).write_bytes(pathlib.Path(d,f).read_bytes().replace(b'#[no_mangle]',b'').replace(b'//!',b'//') if not f.endswith('.bin') else pathlib.Path(d,f).read_bytes())
    with open(t/'engine_core.rs','a') as f: f.write('''
pub struct Side { e: Search, hist: Vec<Board> }
impl Side {
    pub fn new(fen: &str) -> Side { Side { e: Search::new(), hist: vec![Board::from_fen(fen).unwrap()] } }
    pub fn legal(&self) -> Vec<u16> { let b = *self.hist.last().unwrap(); let mut l = List::new(); b.pseudo(&mut l);
        l.m[..l.n].iter().filter(|&&m| { let n = b.make(m); !n.attacked(n.bb[b.side][5].trailing_zeros() as usize, n.side) }).map(|&m| pack(m)).collect() }
    pub fn play(&mut self, mv: u16) { let b = *self.hist.last().unwrap(); let mut l = List::new(); b.pseudo(&mut l);
        let m = *l.m[..l.n].iter().find(|&&m| pack(m) == mv).unwrap(); self.hist.push(b.make(m)); }
    // 0 = goes on, 1 = the side to move is mated, 2 = draw
    pub fn result(&self) -> u8 { let b = self.hist.last().unwrap();
        if self.legal().is_empty() { return if b.attacked(b.bb[b.side][5].trailing_zeros() as usize, b.side ^ 1) { 1 } else { 2 }; }
        if dead(b) || b.half >= 100 || self.hist.iter().filter(|x| key(x) == key(b)).count() >= 3 { 2 } else { 0 } }
    pub fn white_to_move(&self) -> bool { self.hist.last().unwrap().side == 0 }
    pub fn think(&mut self, ms: f64) -> (u16, i32, i32) {
        let root = *self.hist.last().unwrap(); let e = &mut self.e;
        e.path = self.hist[..self.hist.len() - 1].iter().map(key).collect();
        e.end = unsafe { now() } + ms; e.stop = false; e.nodes = 0; e.best = 0;
        let (mut done, mut last, mut depth) = (0, 0, 0);
        for d in 1..64 {
            let (lo, hi) = if d >= 5 { (last - 35, last + 35) } else { (-MATE, MATE) };
            let mut s = e.negamax(&root, d, lo, hi, 0, false);
            if !e.stop && (s <= lo || s >= hi) { s = e.negamax(&root, d, -MATE, MATE, 0, false); }
            if e.stop { break; }
            last = s; done = e.best; depth = d;
            if s.abs() > MATE - 200 && d > 8 { break; }
        }
        (if done != 0 { done } else { e.best }, last, depth)
    }
}
''')
mod('o',sys.argv[1]); mod('n',sys.argv[2])
pathlib.Path('/tmp/match.rs').write_text('''#[allow(dead_code)] mod o { include!("/tmp/o/engine_core.rs"); }
#[allow(dead_code)] mod n { include!("/tmp/n/engine_core.rs"); }
const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (first, secs, ms) = (a[0], a[1], a[2] as f64);
    let t = std::time::Instant::now();
    let (mut w, mut d, mut l, mut pair) = (0, 0, 0, first);
    let (mut dn, mut dold, mut cn, mut co) = (0, 0, 0, 0);
    while t.elapsed().as_secs() < secs {
        // one random opening, played once with each colour
        for new_white in [true, false] {
            let (mut x, mut y) = (o::Side::new(START), n::Side::new(START));
            let mut seed = pair.wrapping_mul(0x9E3779B97F4A7C15) | 1;
            for _ in 0..6 { let m = y.legal(); seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
                let mv = m[(seed % m.len() as u64) as usize]; x.play(mv); y.play(mv); }
            let (mut streak, mut ply) = (0i32, 0);
            let score: i32 = loop {   // from the new engine's side: 1, 0, -1
                let r = y.result();
                let new_turn = y.white_to_move() == new_white;
                if r == 1 { break if new_turn { -1 } else { 1 }; }
                if r == 2 || ply > 300 { break 0; }
                let (mv, s, depth) = if new_turn { let v = y.think(ms); dn += v.2; cn += 1; v } else { let v = x.think(ms); dold += v.2; co += 1; v };
                let _ = depth;
                let white = if y.white_to_move() { s } else { -s };
                streak = if white > 800 { streak.max(0) + 1 } else if white < -800 { streak.min(0) - 1 } else { 0 };
                x.play(mv); y.play(mv); ply += 1;
                if streak.abs() >= 8 { break if (streak > 0) == new_white { 1 } else { -1 }; }
            };
            match score { 1 => w += 1, 0 => d += 1, _ => l += 1 }
        }
        pair += 1;
    }
    println!("new: +{w} ={d} -{l}  next_pair={pair}  depth new {:.1} old {:.1}", dn as f64 / cn as f64, dold as f64 / co as f64);
}
''')
subprocess.run('rustc-1.97 --edition 2021 -C opt-level=3 /tmp/match.rs -o /tmp/matchbin 2>&1 | grep -E "^error" -A8; true',shell=True,check=True)
