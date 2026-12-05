//! The look's one hash: splitmix64's finaliser, so a thing drawn from a seed
//! is the same every run and two seeds differ. Look only, never an RNG.

/// `z` scrambled to a well-spread `u64` (splitmix64's finaliser).
pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
