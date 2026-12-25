mod tables { include!("tables.rs"); }
const MG: [i32; 6] = [82, 337, 365, 477, 1025, 0];
const EG: [i32; 6] = [94, 281, 297, 512, 936, 0];
const MATE: i32 = 30000;
const FILE_A: u64 = 0x0101010101010101;
#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" { fn now() -> f64; }
#[cfg(not(target_arch = "wasm32"))]
unsafe fn now() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1e3
}

fn dist(a: usize, b: usize) -> i32 { (a % 8).abs_diff(b % 8).max((a / 8).abs_diff(b / 8)) as i32 }
// endgame terms taken over from the JS engine: escorting passers, the unstoppable pawn, mating a lone king
fn endgame(b: &Board) -> i32 {
    let mut total = 0;
    for c in 0..2 {
        let them = c ^ 1;
        let (ok, tk) = (b.bb[c][5].trailing_zeros() as usize, b.bb[them][5].trailing_zeros() as usize);
        let bare = b.occ(them) == b.bb[them][5] | b.bb[them][0];
        let occ = b.occ(0) | b.occ(1);
        let mut e = 0;
        let mut x = b.bb[c][0];
        while x != 0 {
            let s = x.trailing_zeros() as usize;
            x &= x - 1;
            let file = FILE_A << (s % 8);
            let near = ((file & !(FILE_A << 7)) << 1) | ((file & !FILE_A) >> 1);
            let ahead = if c == 0 { !0u64 << (8 * (s / 8 + 1)) } else { (1u64 << (8 * (s / 8))) - 1 };
            if b.bb[them][0] & ahead & (file | near) != 0 { continue; }
            let r = if c == 0 { s / 8 } else { 7 - s / 8 } as i32;
            let front = if c == 0 { s + 8 } else { s - 8 };
            if occ >> front & 1 == 0 { e += r * 5; }
            e += (5 * dist(tk, front) - 2 * dist(ok, front)) * r / 5;
            if bare && b.occ(them) == b.bb[them][5] | b.bb[them][0] {
                let r = r.max(2);
                let queen = if c == 0 { 56 + s % 8 } else { s % 8 };
                if b.occ(c) & file & ahead == 0 && 7 - r < dist(tk, queen) - (b.side == them) as i32 { e += 620 - (7 - r) * 45; }
            }
        }
        // the other side has only its king, we have pieces and no pawns: drive it to the edge
        if b.occ(them) == b.bb[them][5] && b.bb[c][0] == 0 && b.occ(c) != b.bb[c][5] {
            let (f, r) = (tk % 8, tk / 8);
            let edge = f.min(7 - f).min(r).min(7 - r) as i32;
            e += (3 - edge) * 26 + (14 - (ok % 8).abs_diff(f) as i32 - (ok / 8).abs_diff(r) as i32) * 10;
            let bishop = b.bb[c][2];
            if b.bb[c][3] | b.bb[c][4] == 0 && b.bb[c][1].count_ones() == 1 && bishop.count_ones() == 1 {
                let s = bishop.trailing_zeros() as usize;
                let corners: [usize; 2] = if (s / 8 + s % 8) % 2 == 1 { [7, 56] } else { [0, 63] };
                let d = corners.iter().map(|&k| (k % 8).abs_diff(f) + (k / 8).abs_diff(r)).min().unwrap() as i32;
                e += (7 - d) * 28;
            }
        }
        total += if c == 0 { e } else { -e };
    }
    total
}

// NNUE: for each side 768 piece-square inputs (4 king zones, mirrored so its king is on files a-d) -> H,
// both halves -> 1. Trained on Stockfish scores from the Lichess evaluation database.
const H: usize = 128;
const FT: usize = 4 * 768 * H;
const SIZE: usize = FT + 3 * H + 1;
// i16 little-endian: feature weights and biases x255, output weights and bias x64
static NET: [i16; SIZE] = unsafe { std::mem::transmute::<[u8; 2 * SIZE], [i16; SIZE]>(*include_bytes!("net.bin")) };

// one cached hidden layer per side and king zone, with the pieces it was summed from
#[derive(Clone)]
struct Acc { bb: [[u64; 6]; 2], v: [i16; H] }

thread_local!(static ACC: std::cell::RefCell<Vec<Acc>> = std::cell::RefCell::new({
    let mut v = [0i16; H];
    v.copy_from_slice(&NET[FT..FT + H]);
    vec![Acc { bb: [[0; 6]; 2], v }; 16]
}));

// brings the hidden layer of `side` up to date by adding only what differs from the cached pieces
fn refresh<'a>(cache: &'a mut [Acc], b: &Board, side: usize) -> &'a [i16; H] {
    let k = b.bb[side][5].trailing_zeros() as usize ^ (side * 56);
    let m = if k % 8 > 3 { 7 } else { 0 };
    let k = k ^ m;
    let zone = if k / 8 == 0 { (k % 8 > 1) as usize } else if k / 8 == 1 { 2 } else { 3 };
    let acc = &mut cache[side * 8 + zone * 2 + (m > 0) as usize];
    for c in 0..2 {
        for t in 0..6 {
            let mut x = b.bb[c][t] ^ acc.bb[c][t];
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                let i = zone * 768 + (c ^ side) * 384 + t * 64 + (s ^ (side * 56) ^ m);
                let w = &NET[i * H..(i + 1) * H];
                if b.bb[c][t] >> s & 1 != 0 { for (a, w) in acc.v.iter_mut().zip(w) { *a = a.wrapping_add(*w); } }
                else { for (a, w) in acc.v.iter_mut().zip(w) { *a = a.wrapping_sub(*w); } }
            }
            acc.bb[c][t] = b.bb[c][t];
        }
    }
    &acc.v
}

fn net(b: &Board) -> i32 {
    let out = FT + H;
    let mut sum = NET[out + 2 * H] as i32 * 255;
    ACC.with_borrow_mut(|cache| for (half, side) in [b.side, b.side ^ 1].into_iter().enumerate() {
        for (a, w) in refresh(cache, b, side).iter().zip(&NET[out + half * H..out + half * H + H]) { sum += (*a).clamp(0, 255) as i32 * *w as i32; }
    });
    let v = (sum as i64 * 400 / (255 * 64)) as i32;
    v.clamp(-15000, 15000)
}

fn hce(b: &Board) -> i32 {
    let (mut mg, mut eg, mut phase) = (0, 0, 0);
    let occ = b.occ(0) | b.occ(1);
    for c in 0..2 {
        let sign = if c == 0 { 1 } else { -1 };
        let (own, pawns, theirs) = (b.occ(c), b.bb[c][0], b.bb[c ^ 1][0]);
        let ek = b.bb[c ^ 1][5].trailing_zeros() as usize;
        let zone = KING[ek] | 1u64 << ek;
        let (mut attackers, mut units) = (0, 0);
        for t in 0..6 {
            if t > 0 && t < 5 {
                let mut x = b.bb[c][t];
                while x != 0 {
                    let s = x.trailing_zeros() as usize;
                    x &= x - 1;
                    let a = match t { 1 => KNIGHT[s], 2 => bishop(s, occ), 3 => rook(s, occ), _ => rook(s, occ) | bishop(s, occ) };
                    let hit = (a & zone).count_ones() as i32;
                    if hit > 0 { attackers += 1; units += hit * [0, 2, 2, 3, 5][t]; }
                }
            }
            let mut x = b.bb[c][t];
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                let i = if c == 0 { s ^ 56 } else { s };
                let (mut m, mut e) = (MG[t] + tables::MG_PST[t][i], EG[t] + tables::EG_PST[t][i]);
                let file = FILE_A << (s % 8);
                let near = ((file & !(FILE_A << 7)) << 1) | ((file & !FILE_A) >> 1);
                let mob = |a: u64| (a & !own).count_ones() as i32;
                match t {
                    0 => {
                        let ahead = if c == 0 { !0u64 << (8 * (s / 8 + 1)) } else { (1u64 << (8 * (s / 8))) - 1 };
                        if theirs & ahead & (file | near) == 0 {
                            let r = if c == 0 { s / 8 } else { 7 - s / 8 };
                            m += [0, 2, 5, 12, 28, 55, 90, 0][r];
                            e += [0, 12, 18, 35, 60, 110, 170, 0][r];
                        }
                        if pawns & near == 0 { m -= 12; e -= 14; }
                        if (pawns & file & ahead) != 0 { m -= 10; e -= 20; }
                    }
                    1 => { let n = mob(KNIGHT[s]) - 4; m += 4 * n; e += 4 * n; }
                    2 => { let n = mob(bishop(s, occ)) - 6; m += 5 * n; e += 5 * n; }
                    3 => {
                        let n = mob(rook(s, occ)) - 7;
                        m += 2 * n; e += 4 * n;
                        if pawns & file == 0 { m += if theirs & file == 0 { 30 } else { 15 }; }
                    }
                    4 => { let n = mob(rook(s, occ) | bishop(s, occ)) - 13; m += n; e += 2 * n; }
                    _ => m += 9 * (KING[s] & pawns).count_ones() as i32,
                }
                mg += sign * m;
                eg += sign * e;
                phase += [0, 1, 1, 2, 4, 0][t];
            }
        }
        if attackers > 1 && b.bb[c][4] != 0 { mg += sign * (units * units / 3).min(400); }
        if b.bb[c][2].count_ones() > 1 { mg += sign * 30; eg += sign * 50; }
    }
    let p = phase.min(24);
    eg += endgame(b);
    let v = (mg * p + eg * (24 - p)) / 24;
    (if b.side == 0 { v } else { -v }) + 12
}

pub fn eval(b: &Board) -> i32 { (net(b) + hce(b)) / 2 }

// no pawns, rooks or queens and at most one minor piece: nobody can mate
fn dead(b: &Board) -> bool {
    let (w, k) = (&b.bb[0], &b.bb[1]);
    w[0] | k[0] | w[3] | k[3] | w[4] | k[4] == 0 && (w[1] | w[2] | k[1] | k[2]).count_ones() <= 1
}
fn see(b: &Board, m: Move) -> i32 {
    const V: [i32; 6] = [100, 320, 330, 500, 900, 20000];
    let to = m.to as usize;
    let mut occ = (b.occ(0) | b.occ(1)) & !(1u64 << m.from);
    let mut gain = [0i32; 32];
    gain[0] = piece_at(b, b.side ^ 1, m.to).map_or(0, |v| V[v]);
    let mut last = V[piece_at(b, b.side, m.from).unwrap()];
    let (mut side, mut d) = (b.side ^ 1, 0);
    while d < 31 {
        let p = &b.bb[side];
        let sets = [PAWN[side ^ 1][to] & p[0], KNIGHT[to] & p[1], bishop(to, occ) & p[2], rook(to, occ) & p[3], (bishop(to, occ) | rook(to, occ)) & p[4], KING[to] & p[5]];
        let Some((t, set)) = sets.iter().enumerate().find(|(_, x)| **x & occ != 0) else { break };
        d += 1;
        gain[d] = last - gain[d - 1];
        last = V[t];
        let from = *set & occ;
        occ &= !(from & from.wrapping_neg());
        side ^= 1;
    }
    while d > 0 { gain[d - 1] = -(-gain[d - 1]).max(gain[d]); d -= 1; }
    gain[0]
}
fn key(b: &Board) -> u64 {
    let mut h = (b.side as u64) | ((b.castle as u64) << 1) | ((b.ep as u64) << 5);
    for c in &b.bb { for x in c { h = (h ^ x).wrapping_mul(0x9E3779B97F4A7C15); h ^= h >> 29; } }
    h
}
// En passant counts only if a pawn can really take, as in the Lichess FENs.
fn book_key(b: &Board) -> u64 {
    let mut x = *b;
    if x.ep < 64 && PAWN[x.side ^ 1][x.ep as usize] & x.bb[x.side][0] == 0 { x.ep = 64; }
    key(&x)
}
/// Sorted little-endian u64: 48 bits of the position key, 16 bits of the move (tools/book.rs).
static BOOK: &[u8] = include_bytes!("book.bin");
fn book_move(b: &Board) -> Option<u16> {
    let k = book_key(b) >> 16;
    let (mut lo, mut hi) = (0, BOOK.len() / 8);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let x = u64::from_le_bytes(BOOK[mid * 8..mid * 8 + 8].try_into().unwrap());
        if x >> 16 == k {
            let mut l = List::new();
            b.pseudo(&mut l);
            return l.m[..l.n].iter().find(|&&m| pack(m) == x as u16 && { let n = b.make(m); !n.attacked(n.bb[b.side][5].trailing_zeros() as usize, n.side) }).map(|_| x as u16);
        }
        if x >> 16 < k { lo = mid + 1; } else { hi = mid; }
    }
    None
}
fn piece_at(b: &Board, c: usize, s: u8) -> Option<usize> { let t = b.sq[s as usize] as usize; if t < 6 && b.bb[c][t] & (1 << s) != 0 { Some(t) } else { None } }
fn pack(m: Move) -> u16 { m.from as u16 | (m.to as u16) << 6 | (m.promo as u16) << 12 }

#[derive(Clone, Copy, Default)]
struct Entry { key: u64, score: i16, mv: u16, depth: i8, flag: u8 }
pub struct Search { skip: u16, tt: Vec<Entry>, path: Vec<u64>, killer: [[u16; 2]; 128], hist: [[i32; 4096]; 2], end: f64, pub nodes: u64, stop: bool, best: u16, cont: Vec<i32>, prev: [usize; 128] }

impl Search {
    pub fn new() -> Search { Search { skip: 0, tt: vec![Entry::default(); 1 << 21], path: Vec::new(), killer: [[0; 2]; 128], hist: [[0; 4096]; 2], end: 0.0, nodes: 0, stop: false, best: 0, cont: vec![0; 2 * 385 * 384], prev: [384; 128] } }
    fn ci(&self, b: &Board, m: Move, ply: usize) -> usize { (b.side * 385 + self.prev[ply]) * 384 + b.sq[m.from as usize] as usize * 64 + m.to as usize }
    fn moves(&self, b: &Board, ttm: u16, ply: usize, noisy: bool, out: &mut [(i32, Move); 256]) -> usize {
        let mut l = List::new();
        b.pseudo(&mut l);
        let mut n = 0;
        for &m in &l.m[..l.n] {
            let victim = piece_at(b, b.side ^ 1, m.to);
            if noisy && victim.is_none() && m.promo != 4 { continue; }
            let k = pack(m);
            let s = if k == ttm { 1 << 30 }
                else if let Some(v) = victim { let base = if see(b, m) >= 0 { 1 << 24 } else { -(1 << 24) }; base + MG[v] * 16 - piece_at(b, b.side, m.from).unwrap() as i32 }
                else if m.promo == 4 { 1 << 23 }
                else if k == self.killer[ply][0] || k == self.killer[ply][1] { 1 << 22 }
                else { self.hist[b.side][(k & 4095) as usize] + self.cont[self.ci(b, m, ply)] };
            out[n] = (s, m);
            n += 1;
        }
        n
    }
    fn negamax(&mut self, b: &Board, mut depth: i32, mut alpha: i32, beta: i32, ply: usize, can_null: bool) -> i32 {
        self.nodes += 1;
        if self.nodes & 1023 == 0 && unsafe { now() } > self.end { self.stop = true; }
        if self.stop { return 0; }
        if ply >= 100 { return eval(b); }
        let h = key(b);
        if ply > 0 && self.path.contains(&h) { return 0; }
        let king = b.bb[b.side][5].trailing_zeros() as usize;
        let check = b.attacked(king, b.side ^ 1);
        // shortcut: in check at 100 half-moves the search goes on, so a mate still counts
        if ply > 0 && (dead(b) || (b.half >= 100 && !check)) { return 0; }
        if check { depth += 1; }
        let quiet = depth <= 0;
        let slot = h as usize & (self.tt.len() - 1);
        let e = self.tt[slot];
        let mut ttm = 0;
        if e.key == h {
            ttm = e.mv;
            let mut s = e.score as i32;
            if s > MATE - 200 { s -= ply as i32; } else if s < 200 - MATE { s += ply as i32; }
            if ply > 0 && e.depth as i32 >= depth.max(0) && (e.flag == 0 || (e.flag == 1 && s >= beta) || (e.flag == 2 && s <= alpha)) { return s; }
        }
        if ttm == 0 && depth >= 4 && !quiet { depth -= 1; }
        let stand = eval(b);
        let mut best = -MATE + ply as i32;
        if quiet {
            best = stand;
            if stand >= beta { return stand; }
            alpha = alpha.max(stand);
        } else if !check && ply > 0 && beta.abs() < MATE - 200 {
            if depth <= 6 && stand - 90 * depth >= beta { return stand; }
            if can_null && depth >= 3 && stand >= beta && b.occ(b.side) != (b.bb[b.side][0] | b.bb[b.side][5]) {
                let mut n = *b;
                n.side ^= 1;
                n.ep = 64;
                self.path.push(h);
                self.prev[ply + 1] = 384;
                let s = -self.negamax(&n, depth - 3 - depth / 4, -beta, -beta + 1, ply + 1, false);
                self.path.pop();
                if s >= beta && !self.stop { return beta; }
            }
        }
        let (mut legal, mut bm, old) = (0, 0u16, alpha);
        self.path.push(h);
        let mut list = [(0, Move::default()); 256];
        let count = self.moves(b, ttm, ply, quiet, &mut list);
        for i in 0..count {
            // pick the best remaining move only when it is needed
            let mut top = i;
            for j in i + 1..count { if list[j].0 > list[top].0 { top = j; } }
            list.swap(i, top);
            let (score, m) = list[i];
            if ply == 0 && self.skip != 0 && pack(m) == self.skip { continue; }
            if quiet && !check && score != 1 << 30 && score < 0 { continue; }
            if quiet && !check && m.promo == 0 && piece_at(b, b.side ^ 1, m.to).map_or(false, |v| stand + MG[v] + 200 <= alpha) { continue; }
            let n = b.make(m);
            if n.attacked(n.bb[b.side][5].trailing_zeros() as usize, n.side) { continue; }
            legal += 1;
            let calm = score < 1 << 22 && score > -(1 << 23);
            if !quiet && !check && calm && depth <= 3 && legal > 4 + depth * depth * 2 { continue; }
            if !quiet && !check && calm && ply > 0 && depth <= 3 && legal > 1 && alpha.abs() < MATE - 200 && stand + 100 + 90 * depth <= alpha
                && !n.attacked(n.bb[n.side][5].trailing_zeros() as usize, b.side) { continue; }
            self.prev[ply + 1] = b.sq[m.from as usize] as usize * 64 + m.to as usize;
            let mut s;
            if quiet || legal == 1 {
                s = -self.negamax(&n, depth - 1, -beta, -alpha, ply + 1, true);
            } else {
                let r = if depth >= 3 && calm && !check && legal > 3 { 1 + (legal > 8) as i32 + (depth > 7) as i32 } else { 0 };
                s = -self.negamax(&n, depth - 1 - r, -alpha - 1, -alpha, ply + 1, true);
                if s > alpha && r > 0 { s = -self.negamax(&n, depth - 1, -alpha - 1, -alpha, ply + 1, true); }
                if s > alpha && s < beta { s = -self.negamax(&n, depth - 1, -beta, -alpha, ply + 1, true); }
            }
            if self.stop { break; }
            if s > best { best = s; }
            if s > alpha { alpha = s; bm = pack(m); if ply == 0 { self.best = bm; } }
            if alpha >= beta {
                if calm {
                    if self.killer[ply][0] != bm { self.killer[ply][1] = self.killer[ply][0]; self.killer[ply][0] = bm; }
                    let x = &mut self.hist[b.side][(bm & 4095) as usize];
                    *x = (*x + depth * depth).min(1 << 20);
                    let i_c = self.ci(b, m, ply);
                    self.cont[i_c] = (self.cont[i_c] + depth * depth).min(1 << 20);
                    for &(sc, q) in &list[..i] {
                        if sc > -(1 << 23) && sc < 1 << 22 {
                            let y = &mut self.hist[b.side][(pack(q) & 4095) as usize];
                            *y = (*y - depth * depth).max(-(1 << 20));
                            let j = self.ci(b, q, ply);
                            self.cont[j] = (self.cont[j] - depth * depth).max(-(1 << 20));
                        }
                    }
                }
                break;
            }
        }
        self.path.pop();
        if self.stop { return 0; }
        if !quiet && legal == 0 { return if check { -MATE + ply as i32 } else { 0 }; }
        let mut s = best;
        if s > MATE - 200 { s += ply as i32; } else if s < 200 - MATE { s -= ply as i32; }
        // a root searched without its best move must not be remembered as the position's score
        if ply > 0 || self.skip == 0 { self.tt[slot] = Entry { key: h, score: s as i16, mv: if bm != 0 { bm } else { ttm }, depth: depth.max(0) as i8, flag: if best >= beta { 1 } else if best <= old { 2 } else { 0 } }; }
        best
    }
}

static mut BUF: [u8; 16384] = [0; 16384];
static mut ENGINE: Option<Search> = None;
static mut INFO: [i32; 3] = [0; 3];
#[no_mangle] pub extern "C" fn buffer() -> *mut u8 { unsafe { std::ptr::addr_of_mut!(BUF) as *mut u8 } }
#[no_mangle] pub extern "C" fn clear() { unsafe { *std::ptr::addr_of_mut!(ENGINE) = None; } }
#[no_mangle] pub extern "C" fn info(i: usize) -> i32 { unsafe { INFO[i] } }
/// The buffer holds FENs separated by ';' (game history, current position last).
#[no_mangle]
pub extern "C" fn search(len: usize, ms: f64) -> u32 {
    let text = unsafe { std::slice::from_raw_parts(buffer(), len) };
    let text = std::str::from_utf8(text).unwrap_or("");
    // a "move|" prefix (analysis, pondering) also turns the opening book off
    let use_book = !text.contains('|');
    let (skip, text) = match text.split_once('|') { Some((m, rest)) => (m.parse().unwrap_or(0), rest), None => (0u16, text) };
    let boards: Vec<Board> = text.split(';').filter_map(Board::from_fen).collect();
    let Some((root, past)) = boards.split_last() else { return 0 };
    if use_book {
        if let Some(m) = book_move(root) { unsafe { INFO = [0; 3]; } return m as u32; }
    }
    let e = unsafe { (*std::ptr::addr_of_mut!(ENGINE)).get_or_insert_with(Search::new) };
    e.path = past.iter().map(key).collect();
    e.end = unsafe { now() } + ms;
    e.stop = false;
    e.nodes = 0;
    e.best = 0;
    e.skip = skip;
    let mut done = 0;
    let mut last = 0;
    for d in 1..=40 {
        let (lo, hi) = if d >= 5 { (last - 35, last + 35) } else { (-MATE, MATE) };
        let mut s = e.negamax(root, d, lo, hi, 0, false);
        if !e.stop && (s <= lo || s >= hi) { s = e.negamax(root, d, -MATE, MATE, 0, false); }
        last = s;
        if e.stop { break; }
        done = e.best;
        unsafe { INFO = [d, s, e.nodes as i32]; }
        if s.abs() > MATE - 200 && d > 8 { break; }
    }
    (if done != 0 { done } else { e.best }) as u32
}
