// usage: zcat data | train <hidden> <epochs> <out.bin>
#[allow(dead_code)] mod core { include!("engine_core.rs");
    // white-perspective features, side to move, or None for a noisy position
    pub fn features(fen: &str, mv: &str) -> Option<(Vec<u16>, usize)> {
        let b = Board::from_fen(fen)?;
        if b.attacked(b.bb[b.side][5].trailing_zeros() as usize, b.side ^ 1) { return None; }
        let m = mv.as_bytes();
        let sq = |i: usize| (m[i + 1] - b'1') as usize * 8 + (m[i] - b'a') as usize;
        let (from, to) = (sq(0), sq(2));
        if b.sq[to] < 6 && b.occ(b.side ^ 1) >> to & 1 != 0 { return None; }
        if m.len() > 4 || (b.sq[from] == 0 && from % 8 != to % 8) { return None; }
        let mut f = Vec::new();
        for c in 0..2 { for t in 0..6 { let mut x = b.bb[c][t]; while x != 0 {
            f.push((c * 384 + t * 64 + x.trailing_zeros() as usize) as u16); x &= x - 1; } } }
        Some((f, b.side))
    }
}
use std::io::{BufRead, Read, Write};
#[repr(C)] #[derive(Clone, Copy)] struct P { f: [u16; 32], n: u8, stm: u8, y: f32 }
struct Rng(u64);
impl Rng { fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } }
fn flip(f: u16) -> usize { let f = f as usize; ((f / 384) ^ 1) * 384 + (f % 384 ^ 56) }

fn convert(path: &str) {
    let mut data = Vec::new();
    let (mut agree, mut decided) = (0usize, 0usize);
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut it = line.trim_end().split('\t');
        let (fen, cp, mv) = (it.next().unwrap(), it.next().unwrap().parse::<i32>().unwrap(), it.next().unwrap());
        let Some((f, stm)) = core::features(fen, mv) else { continue };
        if f.len() > 32 { continue; }
        // sanity check of the score's point of view: does its sign follow White's material?
        let mat: i32 = f.iter().map(|&x| [1, 3, 3, 5, 9, 0][(x % 384 / 64) as usize] * if x < 384 { 1 } else { -1 }).sum();
        if stm == 1 && mat.abs() >= 3 && cp != 0 { decided += 1; agree += ((mat > 0) == (cp > 0)) as usize; }
        let score = if stm == 0 { cp } else { -cp }.clamp(-3000, 3000);
        let mut p = P { f: [0; 32], n: f.len() as u8, stm: stm as u8, y: 1.0 / (1.0 + (-(score as f32) / 400.0).exp()) };
        p.f[..f.len()].copy_from_slice(&f);
        data.push(p);
    }
    println!("positions {}  white-view agreement (black to move) {:.3}", data.len(), agree as f64 / decided as f64);
    let mut rng = Rng(12345);
    for i in (1..data.len()).rev() { let j = (rng.next() % (i as u64 + 1)) as usize; data.swap(i, j); }
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, std::mem::size_of_val(&data[..])) };
    std::fs::File::create(path).unwrap().write_all(bytes).unwrap();
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "convert" { return convert(&a[1]); }
    let (h, epochs): (usize, usize) = (a[0].parse().unwrap(), a[1].parse().unwrap());
    let limit: f64 = a[3].parse().unwrap();
    let mut rng = Rng(12345);
    let data: Vec<P> = {
        let mut f = std::fs::File::open("data.bin").unwrap();
        let n = f.metadata().unwrap().len() as usize / std::mem::size_of::<P>();
        let mut d = vec![P { f: [0; 32], n: 0, stm: 0, y: 0.0 }; n];
        f.read_exact(unsafe { std::slice::from_raw_parts_mut(d.as_mut_ptr() as *mut u8, n * std::mem::size_of::<P>()) }).unwrap();
        d
    };
    let val = 200_000;
    let n = data.len() - val;
    // layout: 768*h feature weights, h biases, 2h output weights, 1 output bias
    let (bias, out, ob) = (3840 * h, 3841 * h, 3843 * h);
    let mut w: Vec<f32> = (0..3843 * h + 1).map(|_| (rng.next() % 2001) as f32 / 1000.0 - 1.0).collect();
    for i in 0..w.len() { w[i] *= if i < bias { 0.05 } else if i < out { 0.0 } else { 0.1 }; }
    for i in bias..out { w[i] = 0.2; }
    w[ob] = 0.0;
    let (mut m, mut v, mut g) = (vec![0f32; w.len()], vec![0f32; w.len()], vec![0f32; w.len()]);
    let (mut acc, mut back) = (vec![0f32; 2 * h], vec![0f32; 2 * h]);
    let batch = 16384;
    let mut t = 0;
    let (mut b1t, mut b2t) = (1f32, 1f32);
    let ck = format!("{}.ck", a[2]);
    let mut done = 0;
    if let Ok(mut f) = std::fs::File::open(&ck) {
        let mut b = Vec::new(); f.read_to_end(&mut b).unwrap();
        let x: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let l = w.len();
        w.copy_from_slice(&x[..l]); m.copy_from_slice(&x[l..2 * l]); v.copy_from_slice(&x[2 * l..3 * l]);
        b1t = x[3 * l]; b2t = x[3 * l + 1]; done = x[3 * l + 2] as usize; rng.0 ^= done as u64 * 7919;
    }
    let started = std::time::Instant::now();
    let mut last = 0.0;
    let mut order: Vec<usize> = (0..n / batch).map(|i| i * batch).collect();
    for epoch in done..epochs {
        if epoch > done && started.elapsed().as_secs_f64() + last > limit { break; }
        for i in (1..order.len()).rev() { let j = (rng.next() % (i as u64 + 1)) as usize; order.swap(i, j); }
        let lr = 0.004 * (0.02f32).powf(epoch as f32 / epochs as f32);
        let clock = std::time::Instant::now();
        let mut loss = 0f64;
        for start in order.iter().copied().chain([n]) {
            let train = start < n;
            let range = if train { start..start + batch } else { n..n + val };
            if !train { println!("epoch {epoch:2} train {:.5}", loss / (n / batch * batch) as f64); loss = 0.0; }
            for p in &data[range] {
                // per perspective: (mirror, bucket) from its own king
                let mut key = [(0usize, 0usize); 2];
                for &x in &p.f[..p.n as usize] {
                    if (x % 384) / 64 == 5 {
                        let c = x as usize / 384;
                        let k = (x % 64) as usize ^ (c * 56);
                        let m = if k % 8 > 3 { 7 } else { 0 };
                        let k = k ^ m;
                        key[c] = (m, if k / 8 == 0 { (k % 8 > 1) as usize } else if k / 8 == 1 { 2 } else { 3 });
                    }
                }
                for s in 0..2 {
                    let a = &mut acc[s * h..(s + 1) * h];
                    a.copy_from_slice(&w[bias..out]);
                    for &f in &p.f[..p.n as usize] {
                        let c = s ^ p.stm as usize;
                        let i = (if c == 0 { f as usize } else { flip(f) }) ^ key[c].0;
                        for r in [key[c].1, 4] { let i = r * 768 + i; for (x, y) in a.iter_mut().zip(&w[i * h..(i + 1) * h]) { *x += *y; } }
                    }
                }
                let mut o = w[ob];
                for i in 0..2 * h { o += w[out + i] * acc[i].clamp(0.0, 1.0); }
                let q = 1.0 / (1.0 + (-o).exp());
                let e = q - p.y;
                loss += (e * e) as f64;
                if !train { continue; }
                let d = 2.0 * e * q * (1.0 - q) / batch as f32;
                g[ob] += d;
                for i in 0..2 * h {
                    g[out + i] += d * acc[i].clamp(0.0, 1.0);
                    back[i] = if acc[i] > 0.0 && acc[i] < 1.0 { d * w[out + i] } else { 0.0 };
                }
                for s in 0..2 {
                    let b = &back[s * h..(s + 1) * h];
                    for (x, y) in g[bias..out].iter_mut().zip(b) { *x += *y; }
                    for &f in &p.f[..p.n as usize] {
                        let c = s ^ p.stm as usize;
                        let i = (if c == 0 { f as usize } else { flip(f) }) ^ key[c].0;
                        for r in [key[c].1, 4] { let i = r * 768 + i; for (x, y) in g[i * h..(i + 1) * h].iter_mut().zip(b) { *x += *y; } }
                    }
                }
            }
            if !train { println!("         valid {:.5}  ({:.0?})", loss / val as f64, clock.elapsed()); break; }
            t += 1;
            b1t *= 0.9; b2t *= 0.999;
            let step = lr * (1.0 - b2t).sqrt() / (1.0 - b1t);
            for i in 0..w.len() {
                m[i] = 0.9 * m[i] + 0.1 * g[i];
                v[i] = 0.999 * v[i] + 0.001 * g[i] * g[i];
                w[i] -= step * m[i] / (v[i].sqrt() + 1e-8);
                g[i] = 0.0;
            }
        }
        std::fs::File::create(&a[2]).unwrap().write_all(&w.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        std::io::stdout().flush().unwrap();
        last = clock.elapsed().as_secs_f64();
        let x: Vec<u8> = w.iter().chain(&m).chain(&v).chain(&[b1t, b2t, (epoch + 1) as f32]).flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(&ck, x).unwrap();
    }
    let _ = t;
}
