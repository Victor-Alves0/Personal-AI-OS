//! Stand-in for `libcrux-hacl-rs` and `libcrux-macros`, reduced to what the
//! files in this folder use.

pub(crate) use super::support as lib;
pub(crate) use super::support as krml;

pub(crate) mod fstar {
    pub mod uint8 {
        // Not inlined, so that LLVM cannot turn the mask back into a comparison and a branch.
        #[inline(never)]
        pub fn eq_mask(a: u8, b: u8) -> u8 {
            let x = a ^ b;
            let minus_x = (!x).wrapping_add(1u8);
            let x_or_minus_x = x | minus_x;
            let xnx = x_or_minus_x.wrapping_shr(7);
            xnx.wrapping_sub(1u8)
        }
    }
    pub mod uint64 {
        // Not inlined, so that LLVM cannot turn the mask back into a comparison and a branch.
        #[inline(never)]
        pub fn eq_mask(a: u64, b: u64) -> u64 {
            let x = a ^ b;
            let minus_x = (!x).wrapping_add(1u64);
            let x_or_minus_x = x | minus_x;
            let xnx = x_or_minus_x.wrapping_shr(63);
            xnx.wrapping_sub(1u64)
        }

        // Not inlined, so that LLVM cannot turn the mask back into a comparison and a branch.
        #[inline(never)]
        pub fn gte_mask(a: u64, b: u64) -> u64 {
            let x = a;
            let y = b;
            let x_xor_y = x ^ y;
            let x_sub_y = x.wrapping_sub(y);
            let x_sub_y_xor_y = x_sub_y ^ y;
            let q = x_xor_y | x_sub_y_xor_y;
            let x_xor_q = x ^ q;
            let x_xor_q_ = x_xor_q.wrapping_shr(63);
            x_xor_q_.wrapping_sub(1u64)
        }
    }
    pub mod uint128 {
        #![allow(non_camel_case_types)]
        pub type uint128 = u128;
        #[inline]
        pub fn add_mod(x: uint128, y: uint128) -> uint128 {
            x.wrapping_add(y)
        }
        #[inline]
        pub fn add(x: uint128, y: uint128) -> uint128 {
            x.wrapping_add(y)
        }
        #[inline]
        pub fn mul_wide(x: u64, y: u64) -> uint128 {
            x as u128 * y as u128
        }
        #[inline]
        pub fn shift_left(x: uint128, y: u32) -> uint128 {
            x.wrapping_shl(y)
        }
        #[inline]
        pub fn shift_right(x: uint128, y: u32) -> uint128 {
            x.wrapping_shr(y)
        }
        #[inline]
        pub fn uint64_to_uint128(x: u64) -> uint128 {
            x as u128
        }
        #[inline]
        pub fn uint128_to_uint64(x: uint128) -> u64 {
            x as u64
        }
    }
}

pub(crate) mod lowstar {
    pub mod ignore {
        pub fn ignore<T>(_: T) {}
    }
    pub mod endianness {
        #[inline]
        pub fn load32_le(bytes: &[u8]) -> u32 {
            u32::from_le_bytes(bytes[0..4].try_into().unwrap())
        }
        #[inline]
        pub fn store32_le(bytes: &mut [u8], x: u32) {
            bytes[0..4].copy_from_slice(&u32::to_le_bytes(x))
        }
        #[inline]
        pub fn load64_le(bytes: &[u8]) -> u64 {
            u64::from_le_bytes(bytes[0..8].try_into().unwrap())
        }
        #[inline]
        pub fn store64_le(bytes: &mut [u8], x: u64) {
            bytes[0..8].copy_from_slice(&u64::to_le_bytes(x))
        }
        #[inline]
        pub fn load64_be(bytes: &[u8]) -> u64 {
            u64::from_be_bytes(bytes[0..8].try_into().unwrap())
        }
        #[inline]
        pub fn store64_be(bytes: &mut [u8], x: u64) {
            bytes[0..8].copy_from_slice(&u64::to_be_bytes(x))
        }
        #[inline]
        pub fn store128_be(bytes: &mut [u8], x: u128) {
            bytes[0..16].copy_from_slice(&u128::to_be_bytes(x))
        }
    }
}

pub(crate) mod bignum {
    pub mod bignum_base {
        pub fn bn_get_bits_u64(len: u32, b: &[u64], i: u32, l: u32) -> u64 {
            let i1: u32 = i.wrapping_div(64u32);
            let j: u32 = i.wrapping_rem(64u32);
            let p1: u64 = (b[i1 as usize]).wrapping_shr(j);
            let ite: u64 = if i1.wrapping_add(1u32) < len && 0u32 < j {
                p1 | (b[i1.wrapping_add(1u32) as usize]).wrapping_shl(64u32.wrapping_sub(j))
            } else {
                p1
            };
            ite & 1u64.wrapping_shl(l).wrapping_sub(1u64)
        }
    }
}

pub(crate) mod streaming_types {
    #![allow(non_camel_case_types)]
    #[derive(PartialEq, Clone, Copy)]
    pub enum error_code {
        Success,
        MaximumLengthExceeded,
    }
    #[derive(PartialEq, Clone)]
    pub struct state_64 {
        pub block_state: [u64; 8],
        pub buf: [u8; 128],
        pub total_len: u64,
    }
}

/// Stand-in for `libcrux-secrets`.
pub(crate) mod secrets {
    /// Upstream wipes with `unsafe` volatile writes; here on a best-effort basis.
    pub trait Zeroize {
        fn zeroize(&mut self);
    }
    macro_rules! number {
        ($($t:ty)*) => {$(
            impl Zeroize for $t {
                #[inline]
                fn zeroize(&mut self) {
                    *self = 0;
                    core::hint::black_box(self);
                }
            }
        )*};
    }
    number!(u8 u32 u64 usize);
    impl<T: Zeroize> Zeroize for [T] {
        #[inline]
        fn zeroize(&mut self) {
            self.iter_mut().for_each(T::zeroize)
        }
    }
    impl<T: Zeroize, const N: usize> Zeroize for [T; N] {
        #[inline]
        fn zeroize(&mut self) {
            self.iter_mut().for_each(T::zeroize)
        }
    }
    /// Marks for upstream's own memory checker. They do nothing in a normal build.
    pub fn ct_classify<T: ?Sized>(_: &T) {}
    pub fn ct_declassify<T: ?Sized>(_: &T) {}
}

pub(crate) mod memzero0 {
    /// Upstream leaves this empty; here it does wipe.
    pub fn memzero<T: Copy + Default>(x: &mut [T], len: u32) {
        x[..len as usize].fill(T::default());
        core::hint::black_box(x);
    }
}

/// Upstream is a procedural macro that repeats the body at compile time. This
/// is the same loop, left for the compiler to unroll.
macro_rules! unroll_for {
    ($n:expr, $i:ident, $start:expr, $step:expr, $body:expr $(,)?) => {{
        let mut k: u32 = 0;
        while k < $n {
            let $i: u32 = $start + k * $step;
            $body;
            k += 1;
        }
    }};
}
pub(crate) use unroll_for;
