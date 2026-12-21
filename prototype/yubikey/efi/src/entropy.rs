use zeroize::Zeroizing;

pub fn cpu_random(output: &mut [u8]) -> Result<(), &'static str> {
    use core::arch::x86_64::{__cpuid, _rdrand64_step};

    if __cpuid(1).ecx & (1 << 30) == 0 {
        return Err("No UEFI RNG or CPU RDRAND");
    }
    fill(output, |word| unsafe { _rdrand64_step(word) == 1 })
}

fn fill(output: &mut [u8], mut step: impl FnMut(&mut u64) -> bool) -> Result<(), &'static str> {
    let mut previous = Zeroizing::new(0u64);
    let mut word = Zeroizing::new(0u64);
    for chunk in output.chunks_mut(8) {
        if !(0..10).any(|_| step(&mut word)) {
            return Err("CPU random generator failed");
        }
        if *word == 0 || *word == u64::MAX || *word == *previous {
            return Err("Invalid CPU random output");
        }
        *previous = *word;
        chunk.copy_from_slice(&word.to_le_bytes()[..chunk.len()]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_each_word_and_bound_failures() {
        let mut calls = 0;
        let mut output = [0; 32];
        fill(&mut output, |word| {
            calls += 1;
            *word = calls;
            calls % 10 == 0
        })
        .unwrap();
        assert_eq!(calls, 40);
        assert_eq!(output[24..], 40u64.to_le_bytes());
        assert!(fill(&mut output, |_| { calls += 1; false }).is_err());
        assert_eq!(calls, 50);
    }

    #[test]
    fn reject_stuck_cpu_output() {
        for value in [0, u64::MAX, 42] {
            assert!(fill(&mut [0; 32], |word| {
                *word = value;
                true
            }).is_err());
        }
    }

    #[test]
    fn native_cpu_if_available() {
        let mut nonce = [0; 8];
        if !std::is_x86_feature_detected!("rdrand") {
            assert!(cpu_random(&mut nonce).is_err());
            return;
        }
        cpu_random(&mut nonce).unwrap();
        let mut seed = Zeroizing::new([0; 32]);
        cpu_random(&mut *seed).unwrap();
        assert_ne!(nonce, [0; 8]);
        assert!(seed[..8] != nonce);
    }
}
