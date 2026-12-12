use std::ptr;

pub mod vault {
    include!(concat!(env!("OUT_DIR"), "/sealed_vault.rs"));
}

/// Zeroizing byte buffer that scrubs itself via volatile writes on Drop.
pub struct ZeroizingVec {
    inner: Vec<u8>,
}

impl ZeroizingVec {
    pub fn new(inner: Vec<u8>) -> Self {
        Self { inner }
    }
    pub fn as_slice(&self) -> &[u8] {
        &self.inner
    }
    pub fn into_string_lossy(self) -> String {
        String::from_utf8_lossy(&self.inner).into_owned()
    }
}

impl Drop for ZeroizingVec {
    fn drop(&mut self) {
        for b in &mut self.inner {
            unsafe {
                ptr::write_volatile(b, 0);
            }
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
}

/// Opaque predicate guaranteed true for any `x`: (x * (x + 1)) is always even.
#[inline(never)]
pub fn opaque_truth(x: u64) -> bool {
    let v = x.wrapping_mul(x.wrapping_add(1));
    (v & 1) == 0
}

#[inline(never)]
fn reconstruct_keys(salt: u64) -> (u64, u64) {
    let mut guard: u64 = 0;
    if !opaque_truth(salt ^ 0x5A5A_A5A5) {
        guard = 0xDEAD_BEEF_CAFE_BABE;
    }
    let ka = (vault::KEY_S_A2 ^ vault::KEY_S_A1.rotate_left(13)) ^ guard;
    let kb = vault::KEY_S_B2.wrapping_add(vault::KEY_S_B1.rotate_right(7)).wrapping_sub(guard);
    (ka, kb)
}

#[inline(never)]
fn derive_stream_byte(k_a: u64, k_b: u64, tag: u32, pos: usize) -> u8 {
    let mut st = k_a
        .wrapping_add((tag as u64).wrapping_mul(0xD1B5_4A32_D192_ED03))
        .wrapping_add((pos as u64).wrapping_mul(0x94D0_49BB_1331_11EB));
    st ^= k_b.rotate_left((pos as u32 * 7 + tag) & 63);
    st = (st ^ (st >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    st = (st ^ (st >> 31)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((st ^ (st >> 27)) & 0xFF) as u8
}

#[inline(never)]
pub fn unseal_blob(enc: &[u8], tag: u32) -> ZeroizingVec {
    let (ka, kb) = reconstruct_keys((tag as u64).wrapping_mul(0x1F2E_3D4C));
    let mut out = Vec::with_capacity(enc.len());
    let mut prev: u8 = ((tag.wrapping_mul(0x45D9_F3B)) >> 16) as u8;
    for (i, &rot) in enc.iter().enumerate() {
        let ks = derive_stream_byte(ka, kb, tag, i);
        let sub = rot.rotate_right(((i as u32 + tag) & 7) as u32);
        let mixed = vault::INV_SBOX[sub as usize];
        let plain = (mixed ^ prev).wrapping_sub(ks);
        out.push(plain);
        prev = rot.wrapping_add(ks ^ 0xA5);
    }
    ZeroizingVec::new(out)
}

pub fn unseal_string(enc: &[u8], tag: u32) -> String {
    unseal_blob(enc, tag).into_string_lossy()
}

pub fn unseal_u64_vec(enc: &[u8], tag: u32) -> Vec<u64> {
    let raw = unseal_blob(enc, tag);
    let s = raw.as_slice();
    let count = s.len() / 8;
    let mut res = Vec::with_capacity(count);
    for i in 0..count {
        let mut arr = [0u8; 8];
        arr.copy_from_slice(&s[i * 8..(i + 1) * 8]);
        res.push(u64::from_le_bytes(arr));
    }
    res
}

pub fn unseal_u32_vec(enc: &[u8], tag: u32) -> Vec<u32> {
    let raw = unseal_blob(enc, tag);
    let s = raw.as_slice();
    let count = s.len() / 4;
    let mut res = Vec::with_capacity(count);
    for i in 0..count {
        let mut arr = [0u8; 4];
        arr.copy_from_slice(&s[i * 4..(i + 1) * 4]);
        res.push(u32::from_le_bytes(arr));
    }
    res
}

/// Keyed 64-bit MAC for profile integrity protection against save tampering.
fn keyed_mac(data: &[u8], salt: &[u8]) -> u64 {
    let (ka, kb) = reconstruct_keys(0xA55A_5AA5_1234_5678);
    let mut h: u64 = 0xCBF2_9CE4_8422_2325 ^ ka;
    for &b in salt {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01B3);
    }
    for (i, &b) in data.iter().enumerate() {
        h ^= (b as u64).wrapping_add((i as u64).wrapping_mul(17));
        h = h.rotate_left(11).wrapping_mul(0x1000_0000_01B3);
    }
    h ^= kb;
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 27)
}

/// Seal serialized profile bytes with stream cipher + MAC -> hex string.
pub fn seal_profile_hex(plain: &[u8]) -> String {
    let salt = unseal_blob(vault::BLOB_STATE_SALT, vault::BLOB_STATE_SALT_TAG);
    let mac = keyed_mac(plain, salt.as_slice());
    let (ka, kb) = reconstruct_keys(mac);
    let mut buf = Vec::with_capacity(8 + plain.len());
    buf.extend_from_slice(&mac.to_le_bytes());
    let tag = (mac as u32) ^ 0x7731_99AF;
    for (i, &b) in plain.iter().enumerate() {
        let ks = derive_stream_byte(ka, kb, tag, i);
        buf.push(b ^ ks);
    }
    to_hex(&buf)
}

/// Verify MAC and decrypt hex profile string. Returns None if tampered or malformed.
pub fn unseal_profile_hex(hex: &str) -> Option<Vec<u8>> {
    let raw = from_hex(hex)?;
    if raw.len() < 8 {
        return None;
    }
    let mut mac_bytes = [0u8; 8];
    mac_bytes.copy_from_slice(&raw[0..8]);
    let expected_mac = u64::from_le_bytes(mac_bytes);
    let (ka, kb) = reconstruct_keys(expected_mac);
    let tag = (expected_mac as u32) ^ 0x7731_99AF;
    let mut plain = Vec::with_capacity(raw.len() - 8);
    for (i, &b) in raw[8..].iter().enumerate() {
        let ks = derive_stream_byte(ka, kb, tag, i);
        plain.push(b ^ ks);
    }
    let salt = unseal_blob(vault::BLOB_STATE_SALT, vault::BLOB_STATE_SALT_TAG);
    let actual_mac = keyed_mac(&plain, salt.as_slice());
    if actual_mac == expected_mac {
        Some(plain)
    } else {
        None
    }
}

fn to_hex(bytes: &[u8]) -> String {
    const LUT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(LUT[(b >> 4) as usize] as char);
        out.push(LUT[(b & 0x0F) as usize] as char);
    }
    out
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    let bytes = s.as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.chunks(2) {
        let hi = hex_val(chunk[0])?;
        let lo = hex_val(chunk[1])?;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}
