// MarkChessBot core in Rust, stage 1: board, FEN, legal move generation, perft.
// Squares: 0 = a1 .. 63 = h8. Pieces: 0 P, 1 N, 2 B, 3 R, 4 Q, 5 K.
#[derive(Clone, Copy)]
pub struct Board { bb: [[u64; 6]; 2], side: usize, castle: u8, ep: u8, sq: [u8; 64], half: u8 }
#[derive(Clone, Copy, Default)]
pub struct Move { from: u8, to: u8, promo: u8 }

const fn leaper(d: &[(i32, i32)]) -> [u64; 64] {
    let mut t = [0u64; 64];
    let mut s = 0;
    while s < 64 {
        let mut i = 0;
        while i < d.len() {
            let f = (s % 8) as i32 + d[i].0;
            let r = (s / 8) as i32 + d[i].1;
            if f >= 0 && f < 8 && r >= 0 && r < 8 { t[s] |= 1 << (r * 8 + f); }
            i += 1;
        }
        s += 1;
    }
    t
}
const fn ray(df: i32, dr: i32) -> [u64; 64] {
    let mut t = [0u64; 64];
    let mut s = 0;
    while s < 64 {
        let (mut f, mut r) = ((s % 8) as i32 + df, (s / 8) as i32 + dr);
        while f >= 0 && f < 8 && r >= 0 && r < 8 { t[s] |= 1 << (r * 8 + f); f += df; r += dr; }
        s += 1;
    }
    t
}
static KNIGHT: [u64; 64] = leaper(&[(1,2),(2,1),(2,-1),(1,-2),(-1,-2),(-2,-1),(-2,1),(-1,2)]);
static KING: [u64; 64] = leaper(&[(1,0),(1,1),(0,1),(-1,1),(-1,0),(-1,-1),(0,-1),(1,-1)]);
static PAWN: [[u64; 64]; 2] = [leaper(&[(-1,1),(1,1)]), leaper(&[(-1,-1),(1,-1)])];
// the first four directions go up the board, the last four go down
static RAYS: [[u64; 64]; 8] = [ray(0,1), ray(1,0), ray(1,1), ray(-1,1), ray(0,-1), ray(-1,0), ray(-1,-1), ray(1,-1)];

fn slide(s: usize, occ: u64, dirs: [usize; 4]) -> u64 {
    let mut a = 0;
    for d in dirs {
        let mut r = RAYS[d][s];
        let b = r & occ;
        if b != 0 {
            let first = if d < 4 { b.trailing_zeros() } else { 63 - b.leading_zeros() };
            r ^= RAYS[d][first as usize];
        }
        a |= r;
    }
    a
}
fn rook(s: usize, o: u64) -> u64 { slide(s, o, [0, 1, 4, 5]) }
fn bishop(s: usize, o: u64) -> u64 { slide(s, o, [2, 3, 6, 7]) }

pub struct List { m: [Move; 256], n: usize }
impl List {
    fn new() -> List { List { m: [Move::default(); 256], n: 0 } }
    #[inline] fn push(&mut self, x: Move) { self.m[self.n] = x; self.n += 1; }
}
impl Board {
    pub fn from_fen(fen: &str) -> Option<Board> {
        let mut p = fen.split_whitespace();
        let mut b = Board { bb: [[0; 6]; 2], side: 0, castle: 0, ep: 64, sq: [6; 64], half: 0 };
        let (mut r, mut f) = (7i32, 0i32);
        for c in p.next()?.chars() {
            if c == '/' { r -= 1; f = 0; }
            else if let Some(n) = c.to_digit(10) { f += n as i32; }
            else {
                let t = "pnbrqk".find(c.to_ascii_lowercase())?;
                if r < 0 || f > 7 { return None; }
                b.bb[c.is_ascii_lowercase() as usize][t] |= 1 << (r * 8 + f);
                b.sq[(r * 8 + f) as usize] = t as u8;
                f += 1;
            }
        }
        b.side = (p.next()? == "b") as usize;
        for c in p.next()?.chars() { if let Some(i) = "KQkq".find(c) { b.castle |= 1 << i; } }
        let e = p.next()?.as_bytes();
        if e.len() == 2 { b.ep = (e[1] - b'1') * 8 + (e[0] - b'a'); }
        b.half = p.next().and_then(|h| h.parse().ok()).unwrap_or(0);
        Some(b)
    }
    fn occ(&self, c: usize) -> u64 { self.bb[c].iter().fold(0, |a, x| a | x) }
    fn attacked(&self, s: usize, by: usize) -> bool {
        let p = &self.bb[by];
        let o = self.occ(0) | self.occ(1);
        PAWN[by ^ 1][s] & p[0] != 0 || KNIGHT[s] & p[1] != 0 || KING[s] & p[5] != 0
            || bishop(s, o) & (p[2] | p[4]) != 0 || rook(s, o) & (p[3] | p[4]) != 0
    }
    fn pseudo(&self, out: &mut List) {
        let us = self.side;
        let (own, their) = (self.occ(us), self.occ(us ^ 1));
        let occ = own | their;
        let mut push = |from: usize, mut t: u64, pawn: bool| while t != 0 {
            let to = t.trailing_zeros() as u8;
            t &= t - 1;
            let from = from as u8;
            if pawn && (to < 8 || to >= 56) { for promo in 1..5 { out.push(Move { from, to, promo }); } }
            else { out.push(Move { from, to, promo: 0 }); }
        };
        for pt in 0..6 {
            let mut pcs = self.bb[us][pt];
            while pcs != 0 {
                let s = pcs.trailing_zeros() as usize;
                pcs &= pcs - 1;
                let t = match pt {
                    0 => {
                        let ep = if self.ep < 64 { 1u64 << self.ep } else { 0 };
                        let one = if us == 0 { s + 8 } else { s - 8 };
                        let mut t = PAWN[us][s] & (their | ep);
                        if occ & (1 << one) == 0 {
                            t |= 1 << one;
                            if s / 8 == [1, 6][us] {
                                let two = if us == 0 { s + 16 } else { s - 16 };
                                if occ & (1 << two) == 0 { t |= 1 << two; }
                            }
                        }
                        t
                    }
                    1 => KNIGHT[s] & !own,
                    2 => bishop(s, occ) & !own,
                    3 => rook(s, occ) & !own,
                    4 => (bishop(s, occ) | rook(s, occ)) & !own,
                    _ => KING[s] & !own,
                };
                push(s, t, pt == 0);
            }
        }
        let base = us * 56;
        let them = us ^ 1;
        let rooks = self.bb[us][3];
        // bits: 1 = short, 2 = long
        let rights = self.castle >> (us * 2);
        if rights & 1 != 0 && occ & (0x60 << base) == 0 && rooks & (1 << (base + 7)) != 0
            && !(4..7).any(|f| self.attacked(base + f, them)) { push(base + 4, 1 << (base + 6), false); }
        if rights & 2 != 0 && occ & (0x0e << base) == 0 && rooks & (1 << base) != 0
            && !(2..5).any(|f| self.attacked(base + f, them)) { push(base + 4, 1 << (base + 2), false); }
    }
    fn make(&self, m: Move) -> Board {
        let mut b = *self;
        let (us, them) = (self.side, self.side ^ 1);
        let (from, to) = (m.from as usize, m.to as usize);
        let pt = self.sq[from] as usize;
        if self.sq[to] < 6 { b.bb[them][self.sq[to] as usize] &= !(1 << to); }
        b.sq[from] = 6;
        b.sq[to] = if m.promo > 0 { m.promo } else { pt as u8 };
        b.bb[us][pt] ^= 1 << from;
        b.bb[us][if m.promo > 0 { m.promo as usize } else { pt }] |= 1 << to;
        if pt == 0 && m.to == self.ep { let v = if us == 0 { to - 8 } else { to + 8 }; b.bb[them][0] &= !(1 << v); b.sq[v] = 6; }
        b.ep = if pt == 0 && from.abs_diff(to) == 16 { ((from + to) / 2) as u8 } else { 64 };
        if pt == 5 && from.abs_diff(to) == 2 {
            let (rf, rt) = if to > from { (from + 3, from + 1) } else { (from - 4, from - 1) };
            b.bb[us][3] ^= (1 << rf) | (1 << rt);
            b.sq[rf] = 6;
            b.sq[rt] = 3;
        }
        for s in [from, to] {
            b.castle &= match s { 4 => !3, 7 => !1, 0 => !2, 60 => !12, 63 => !4, 56 => !8, _ => !0 };
        }
        b.side = them;
        b.half = if pt == 0 || self.sq[to] < 6 { 0 } else { self.half.saturating_add(1) };
        b
    }
    pub fn perft(&self, depth: u32) -> u64 {
        if depth == 0 { return 1; }
        let mut l = List::new();
        self.pseudo(&mut l);
        let mut n = 0;
        for &m in &l.m[..l.n] {
            let b = self.make(m);
            let k = b.bb[self.side][5].trailing_zeros() as usize;
            if !b.attacked(k, b.side) { n += b.perft(depth - 1); }
        }
        n
    }
}

include!("search.rs");
