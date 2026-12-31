//! UAT shortened Reed-Solomon codes. GF(256), primitive polynomial 0x187,
//! first consecutive root 120, symbol step 1 (DO-282).
pub struct Code {
    exp: [u8; 510],
    log: [usize; 256],
}

impl Code {
    pub fn new() -> Self {
        let mut exp = [0; 510];
        let mut log = [0; 256];
        let mut x = 1u16;
        for i in 0..255 {
            exp[i] = x as u8;
            exp[i + 255] = x as u8;
            log[x as usize] = i;
            x <<= 1;
            if x >= 256 {
                x ^= 0x187
            }
        }
        Self { exp, log }
    }

    fn mul(&self, a: u8, b: u8) -> u8 {
        if a == 0 || b == 0 {
            0
        } else {
            self.exp[self.log[a as usize] + self.log[b as usize]]
        }
    }
    fn inverse(&self, x: u8) -> u8 {
        debug_assert_ne!(x, 0);
        self.exp[255 - self.log[x as usize]]
    }
    fn eval(&self, word: &[u8], root: usize) -> u8 {
        word.iter().fold(0, |v, &b| self.mul(v, self.exp[root]) ^ b)
    }

    // Systematic encoder for the local I/Q simulator.
    pub fn encode(&self, data: &[u8], parity: usize) -> Vec<u8> {
        let mut generator = vec![1u8];
        for root in 120..120 + parity {
            generator.push(0);
            for j in (1..generator.len()).rev() {
                generator[j] ^= self.mul(generator[j - 1], self.exp[root]);
            }
        }
        let mut word = data.to_vec();
        word.resize(data.len() + parity, 0);
        for i in 0..data.len() {
            let scale = word[i];
            for (j, &coeff) in generator.iter().enumerate() {
                word[i + j] ^= self.mul(scale, coeff);
            }
        }
        word[..data.len()].copy_from_slice(data);
        word
    }

    pub fn repair(&self, word: &mut [u8], parity: usize) -> Option<usize> {
        let syndromes: Vec<_> = (120..120 + parity).map(|i| self.eval(word, i)).collect();
        if syndromes.iter().all(|&s| s == 0) {
            return Some(0);
        }
        // Berlekamp-Massey, with locator coefficients in ascending order.
        let mut locator = vec![0; parity + 1];
        locator[0] = 1;
        let mut previous = locator.clone();
        let (mut degree, mut shift, mut last) = (0, 1, 1);
        for n in 0..parity {
            let discrepancy =
                (0..=degree).fold(0, |d, i| d ^ self.mul(locator[i], syndromes[n - i]));
            if discrepancy == 0 {
                shift += 1;
                continue;
            }
            let old = locator.clone();
            let scale = self.mul(discrepancy, self.inverse(last));
            for j in shift..=parity {
                locator[j] ^= self.mul(previous[j - shift], scale);
            }
            if degree * 2 <= n {
                degree = n + 1 - degree;
                last = discrepancy;
                previous = old;
                shift = 1;
            } else {
                shift += 1;
            }
        }
        if degree > parity / 2 {
            return None;
        }
        locator.truncate(degree + 1);
        locator.reverse();
        let positions: Vec<_> = (0..word.len())
            .filter(|&i| self.eval(&locator, 255 - i) == 0)
            .collect();
        if positions.len() != degree {
            return None;
        }
        // At most ten unknown symbol magnitudes. Solve the first d syndromes.
        let mut matrix = [[0u8; 11]; 10];
        for i in 0..degree {
            for (j, &pos) in positions.iter().enumerate() {
                matrix[i][j] = self.exp[(120 + i) * pos % 255];
            }
            matrix[i][degree] = syndromes[i];
        }
        for i in 0..degree {
            if matrix[i][i] == 0 {
                return None;
            }
            let inv = self.inverse(matrix[i][i]);
            for entry in &mut matrix[i] {
                *entry = self.mul(*entry, inv);
            }
            let pivot = matrix[i];
            for (j, row) in matrix.iter_mut().take(degree).enumerate() {
                if i == j {
                    continue;
                }
                let k = row[i];
                for (v, b) in row.iter_mut().zip(pivot) {
                    *v ^= self.mul(k, b);
                }
            }
        }
        for (j, pos) in positions.into_iter().enumerate() {
            word[word.len() - 1 - pos] ^= matrix[j][degree];
        }
        (120..120 + parity)
            .all(|r| self.eval(word, r) == 0)
            .then_some(degree)
    }
}

#[test]
fn uat_codewords() {
    let code = Code::new();
    for (n, p) in [(18, 12), (34, 14), (72, 20)] {
        let original = code.encode(&(0..n).collect::<Vec<_>>(), p);
        for count in 0..=p / 2 + 1 {
            let mut damaged = original.clone();
            for i in 0..count {
                damaged[i * 3] ^= 17 + i as u8;
            }
            let result = code.repair(&mut damaged, p);
            if count <= p / 2 {
                assert_eq!(result, Some(count));
                assert_eq!(damaged, original);
            } else {
                assert!(result.is_none());
            }
        }
    }
}
