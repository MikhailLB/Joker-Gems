use std::fs::File;
use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

/// Cryptographically-seeded Xoshiro256** PRNG with entropy mixing.
pub struct GemRng {
    s: [u64; 4],
}

impl GemRng {
    pub fn from_os_entropy() -> Self {
        let mut seed_bytes = [0u8; 32];
        if let Ok(mut f) = File::open("/dev/urandom") {
            let _ = f.read_exact(&mut seed_bytes);
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x4242_1337_ABCD_EF01);

        let mut s = [0u64; 4];
        for i in 0..4 {
            let mut arr = [0u8; 8];
            arr.copy_from_slice(&seed_bytes[i * 8..(i + 1) * 8]);
            s[i] = u64::from_le_bytes(arr) ^ splitmix(nanos.wrapping_add(i as u64 * 0x9E37_79B9));
        }
        if s == [0; 4] {
            s = [
                0x1234_5678_9ABC_DEF0,
                0xFEDC_BA98_7654_3210,
                0xA5A5_5A5A_3C3C_C3C3,
                0x9E37_79B9_7F4A_7C15,
            ];
        }
        let mut rng = Self { s };
        for _ in 0..8 {
            let _ = rng.next_u64();
        }
        rng
    }

    pub fn from_seed(seed: u64) -> Self {
        let mut st = seed;
        let mut s = [0u64; 4];
        for slot in &mut s {
            st = st.wrapping_add(0x9E37_79B9_7F4A_7C15);
            *slot = splitmix(st);
        }
        Self { s }
    }

    pub fn mix_entropy(&mut self, extra: u64) {
        self.s[0] ^= splitmix(extra);
        self.s[2] = self.s[2].wrapping_add(extra.rotate_left(17));
        let _ = self.next_u64();
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    #[inline]
    pub fn range_u32(&mut self, upper_exclusive: u32) -> u32 {
        if upper_exclusive <= 1 {
            return 0;
        }
        (self.next_u64() % (upper_exclusive as u64)) as u32
    }

    #[inline]
    pub fn chance_bps(&mut self, bps: u32) -> bool {
        self.range_u32(10_000) < bps
    }

    /// Weighted index draw from integer weights.
    pub fn weighted_index(&mut self, weights: &[u32]) -> usize {
        let total: u32 = weights.iter().copied().sum();
        if total == 0 {
            return 0;
        }
        let mut roll = self.range_u32(total);
        for (idx, &w) in weights.iter().enumerate() {
            if roll < w {
                return idx;
            }
            roll -= w;
        }
        weights.len().saturating_sub(1)
    }
}

fn splitmix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
