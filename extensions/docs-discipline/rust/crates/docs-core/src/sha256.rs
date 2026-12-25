//! SHA-256 of the value bytes: the fingerprint a doc read computes, and the short hash the
//! renaming rule puts on a shortened name. One instance per call, the whole value fed in slices,
//! its digest the lowercase hex the caller compares. docs-core carries its own copy because the
//! extension's Rust workspace depends on nothing outside the standard library.

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// The digest's state and the bytes not yet in a 64 byte block.
pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    used: usize,
    len: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Sha256 {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            used: 0,
            len: 0,
        }
    }
}

fn block(h: &mut [u32; 8], b: &[u8]) {
    let mut w = [0u32; 64];
    for (i, c) in b.chunks(4).enumerate() {
        if let [a, b1, c1, d] = c {
            w[i] = u32::from_be_bytes([*a, *b1, *c1, *d]);
        }
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut bb, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & bb) ^ (a & c) ^ (bb & c);
        let t2 = s0.wrapping_add(maj);
        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = bb;
        bb = a;
        a = t1.wrapping_add(t2);
    }
    for (x, y) in h.iter_mut().zip([a, bb, c, d, e, f, g, hh]) {
        *x = x.wrapping_add(y);
    }
}

impl Sha256 {
    /// Feed bytes into the digest.
    pub fn update(&mut self, mut b: &[u8]) {
        self.len = self.len.wrapping_add(b.len() as u64);
        while !b.is_empty() {
            let take = (64 - self.used).min(b.len());
            if let (Some(dst), Some(src)) =
                (self.buf.get_mut(self.used..self.used + take), b.get(..take))
            {
                dst.copy_from_slice(src);
            }
            self.used += take;
            b = b.get(take..).unwrap_or(&[]);
            if self.used == 64 {
                let buf = self.buf;
                block(&mut self.h, &buf);
                self.used = 0;
            }
        }
    }

    /// Finish the digest and return its lowercase hex.
    pub fn hex(mut self) -> Vec<u8> {
        let bits = self.len.wrapping_mul(8);
        self.update(&[0x80]);
        while self.used != 56 {
            self.update(&[0]);
        }
        self.update(&bits.to_be_bytes());
        let mut o = Vec::with_capacity(64);
        for v in self.h {
            for c in v.to_be_bytes() {
                o.push(b"0123456789abcdef"[usize::from(c >> 4)]);
                o.push(b"0123456789abcdef"[usize::from(c & 15)]);
            }
        }
        o
    }
}

/// The lowercase hex digest of one buffer.
#[must_use]
pub fn hex(b: &[u8]) -> Vec<u8> {
    let mut s = Sha256::default();
    s.update(b);
    s.hex()
}

/// The lowercase hex digest of one buffer as a string.
#[must_use]
pub fn hex_str(b: &[u8]) -> String {
    String::from_utf8_lossy(&hex(b)).into_owned()
}

#[cfg(test)]
mod tests {
    use super::hex;

    #[test]
    fn the_known_vectors() {
        assert_eq!(
            hex(b""),
            b"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(b"abc"),
            b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            b"248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let million = vec![b'a'; 1_000_000];
        assert_eq!(
            hex(&million),
            b"cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn the_slices_sum_to_the_whole() {
        let body = b"the same bytes fed in pieces";
        let mut s = super::Sha256::default();
        for piece in body.chunks(3) {
            s.update(piece);
        }
        assert_eq!(s.hex(), hex(body));
    }
}
