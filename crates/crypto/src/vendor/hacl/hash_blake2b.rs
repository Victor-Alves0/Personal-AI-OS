#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(dead_code)]

use super::support::*;

#[derive(PartialEq, Clone, Copy)]
pub struct blake2_params<'a> {
    pub digest_length: u8,
    pub key_length: u8,
    pub fanout: u8,
    pub depth: u8,
    pub leaf_length: u32,
    pub node_offset: u64,
    pub node_depth: u8,
    pub inner_length: u8,
    pub salt: &'a [u8],
    pub personal: &'a [u8],
}

fn update_block(
    wv: &mut [u64],
    hash: &mut [u64],
    flag: bool,
    last_node: bool,
    totlen: fstar::uint128::uint128,
    d: &[u8],
) {
    let mut m_w: [u64; 16] = [0u64; 16usize];
    krml::unroll_for!(16, i, 0u32, 1u32, {
        let bj: (&[u8], &[u8]) = d.split_at(i.wrapping_mul(8u32) as usize);
        let u: u64 = lowstar::endianness::load64_le(bj.1);
        let r: u64 = u;
        let x: u64 = r;
        let os: (&mut [u64], &mut [u64]) = m_w.split_at_mut(0usize);
        os.1[i as usize] = x
    });
    let mut mask: [u64; 4] = [0u64; 4usize];
    let wv_14: u64 = if flag { 0xFFFFFFFFFFFFFFFFu64 } else { 0u64 };
    let wv_15: u64 = if last_node {
        0xFFFFFFFFFFFFFFFFu64
    } else {
        0u64
    };
    (&mut mask)[0usize] = fstar::uint128::uint128_to_uint64(totlen);
    (&mut mask)[1usize] =
        fstar::uint128::uint128_to_uint64(fstar::uint128::shift_right(totlen, 64u32));
    (&mut mask)[2usize] = wv_14;
    (&mut mask)[3usize] = wv_15;
    (wv[0usize..16usize]).copy_from_slice(&hash[0usize..16usize]);
    let wv3: (&mut [u64], &mut [u64]) = wv.split_at_mut(12usize);
    krml::unroll_for!(4, i, 0u32, 1u32, {
        let x: u64 = wv3.1[i as usize] ^ (&mask)[i as usize];
        let os: (&mut [u64], &mut [u64]) = wv3.1.split_at_mut(0usize);
        os.1[i as usize] = x
    });
    krml::unroll_for!(12, i, 0u32, 1u32, {
        let start_idx: u32 = i.wrapping_rem(10u32).wrapping_mul(16u32);
        let mut m_st: [u64; 16] = [0u64; 16usize];
        let r0: (&mut [u64], &mut [u64]) = m_st.split_at_mut(0usize);
        let r1: (&mut [u64], &mut [u64]) = r0.1.split_at_mut(4usize);
        let r2: (&mut [u64], &mut [u64]) = r1.1.split_at_mut(4usize);
        let r3: (&mut [u64], &mut [u64]) = r2.1.split_at_mut(4usize);
        let s0: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(0u32) as usize];
        let s1: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(1u32) as usize];
        let s2: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(2u32) as usize];
        let s3: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(3u32) as usize];
        let s4: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(4u32) as usize];
        let s5: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(5u32) as usize];
        let s6: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(6u32) as usize];
        let s7: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(7u32) as usize];
        let s8: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(8u32) as usize];
        let s9: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(9u32) as usize];
        let s10: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(10u32) as usize];
        let s11: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(11u32) as usize];
        let s12: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(12u32) as usize];
        let s13: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(13u32) as usize];
        let s14: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(14u32) as usize];
        let s15: u32 =
            (&super::impl_blake2_constants::sigmaTable)[start_idx.wrapping_add(15u32) as usize];
        let uu____0: u64 = (&m_w)[s2 as usize];
        let uu____1: u64 = (&m_w)[s4 as usize];
        let uu____2: u64 = (&m_w)[s6 as usize];
        r1.0[0usize] = (&m_w)[s0 as usize];
        r1.0[1usize] = uu____0;
        r1.0[2usize] = uu____1;
        r1.0[3usize] = uu____2;
        let uu____3: u64 = (&m_w)[s3 as usize];
        let uu____4: u64 = (&m_w)[s5 as usize];
        let uu____5: u64 = (&m_w)[s7 as usize];
        r2.0[0usize] = (&m_w)[s1 as usize];
        r2.0[1usize] = uu____3;
        r2.0[2usize] = uu____4;
        r2.0[3usize] = uu____5;
        let uu____6: u64 = (&m_w)[s10 as usize];
        let uu____7: u64 = (&m_w)[s12 as usize];
        let uu____8: u64 = (&m_w)[s14 as usize];
        r3.0[0usize] = (&m_w)[s8 as usize];
        r3.0[1usize] = uu____6;
        r3.0[2usize] = uu____7;
        r3.0[3usize] = uu____8;
        let uu____9: u64 = (&m_w)[s11 as usize];
        let uu____10: u64 = (&m_w)[s13 as usize];
        let uu____11: u64 = (&m_w)[s15 as usize];
        r3.1[0usize] = (&m_w)[s9 as usize];
        r3.1[1usize] = uu____9;
        r3.1[2usize] = uu____10;
        r3.1[3usize] = uu____11;
        let x: (&[u64], &[u64]) = r1.0.split_at(0usize);
        let y: (&[u64], &[u64]) = r2.0.split_at(0usize);
        let z: (&[u64], &[u64]) = r3.0.split_at(0usize);
        let w: (&[u64], &[u64]) = r3.1.split_at(0usize);
        let wv_a: (&mut [u64], &mut [u64]) = wv3.0.split_at_mut(0usize);
        let wv_b: (&mut [u64], &mut [u64]) = wv_a.1.split_at_mut(4usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = (wv_b.0[i0 as usize]).wrapping_add(wv_b.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_b.0.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = (wv_b.0[i0 as usize]).wrapping_add(x.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_b.0.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        let wv_a0: (&mut [u64], &mut [u64]) = wv3.1.split_at_mut(0usize);
        let wv_b0: (&mut [u64], &mut [u64]) = wv_b.0.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = wv_a0.1[i0 as usize] ^ wv_b0.1[i0 as usize];
            let os: (&mut [u64], &mut [u64]) = wv_a0.1.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        let r10: &mut [u64] = wv_a0.1;
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = r10[i0 as usize];
            let x10: u64 = x1.wrapping_shr(32u32) | x1.wrapping_shl(32u32);
            let os: (&mut [u64], &mut [u64]) = r10.split_at_mut(0usize);
            os.1[i0 as usize] = x10
        });
        let wv_a1: (&mut [u64], &mut [u64]) = wv_b.1.split_at_mut(4usize);
        let wv_b1: (&mut [u64], &mut [u64]) = wv_a0.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = (wv_a1.1[i0 as usize]).wrapping_add(wv_b1.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a1.1.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        let wv_a2: (&mut [u64], &mut [u64]) = wv_a1.0.split_at_mut(0usize);
        let wv_b2: (&mut [u64], &mut [u64]) = wv_a1.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = wv_a2.1[i0 as usize] ^ wv_b2.1[i0 as usize];
            let os: (&mut [u64], &mut [u64]) = wv_a2.1.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        let r11: &mut [u64] = wv_a2.1;
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = r11[i0 as usize];
            let x10: u64 = x1.wrapping_shr(24u32) | x1.wrapping_shl(40u32);
            let os: (&mut [u64], &mut [u64]) = r11.split_at_mut(0usize);
            os.1[i0 as usize] = x10
        });
        let wv_a3: (&mut [u64], &mut [u64]) = wv_b0.1.split_at_mut(0usize);
        let wv_b3: (&mut [u64], &mut [u64]) = wv_a2.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = (wv_a3.1[i0 as usize]).wrapping_add(wv_b3.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a3.1.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = (wv_a3.1[i0 as usize]).wrapping_add(y.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a3.1.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        let wv_a4: (&mut [u64], &mut [u64]) = wv_b1.1.split_at_mut(0usize);
        let wv_b4: (&mut [u64], &mut [u64]) = wv_a3.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = wv_a4.1[i0 as usize] ^ wv_b4.1[i0 as usize];
            let os: (&mut [u64], &mut [u64]) = wv_a4.1.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        let r12: &mut [u64] = wv_a4.1;
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = r12[i0 as usize];
            let x10: u64 = x1.wrapping_shr(16u32) | x1.wrapping_shl(48u32);
            let os: (&mut [u64], &mut [u64]) = r12.split_at_mut(0usize);
            os.1[i0 as usize] = x10
        });
        let wv_a5: (&mut [u64], &mut [u64]) = wv_b2.1.split_at_mut(0usize);
        let wv_b5: (&mut [u64], &mut [u64]) = wv_a4.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = (wv_a5.1[i0 as usize]).wrapping_add(wv_b5.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a5.1.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        let wv_a6: (&mut [u64], &mut [u64]) = wv_b3.1.split_at_mut(0usize);
        let wv_b6: (&mut [u64], &mut [u64]) = wv_a5.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = wv_a6.1[i0 as usize] ^ wv_b6.1[i0 as usize];
            let os: (&mut [u64], &mut [u64]) = wv_a6.1.split_at_mut(0usize);
            os.1[i0 as usize] = x1
        });
        let r13: &mut [u64] = wv_a6.1;
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x1: u64 = r13[i0 as usize];
            let x10: u64 = x1.wrapping_shr(63u32) | x1.wrapping_shl(1u32);
            let os: (&mut [u64], &mut [u64]) = r13.split_at_mut(0usize);
            os.1[i0 as usize] = x10
        });
        let r14: (&mut [u64], &mut [u64]) = wv_a6.1.split_at_mut(0usize);
        let r20: (&mut [u64], &mut [u64]) = wv_b6.1.split_at_mut(0usize);
        let r30: (&mut [u64], &mut [u64]) = wv_b5.1.split_at_mut(0usize);
        let r110: &mut [u64] = r14.1;
        let x0: u64 = r110[1usize];
        let x1: u64 = r110[2usize];
        let x2: u64 = r110[3usize];
        let x3: u64 = r110[0usize];
        r110[0usize] = x0;
        r110[1usize] = x1;
        r110[2usize] = x2;
        r110[3usize] = x3;
        let r111: &mut [u64] = r20.1;
        let x00: u64 = r111[2usize];
        let x10: u64 = r111[3usize];
        let x20: u64 = r111[0usize];
        let x30: u64 = r111[1usize];
        r111[0usize] = x00;
        r111[1usize] = x10;
        r111[2usize] = x20;
        r111[3usize] = x30;
        let r112: &mut [u64] = r30.1;
        let x01: u64 = r112[3usize];
        let x11: u64 = r112[0usize];
        let x21: u64 = r112[1usize];
        let x31: u64 = r112[2usize];
        r112[0usize] = x01;
        r112[1usize] = x11;
        r112[2usize] = x21;
        r112[3usize] = x31;
        let wv_a7: (&mut [u64], &mut [u64]) = wv_b4.1.split_at_mut(0usize);
        let wv_b7: (&mut [u64], &mut [u64]) = r14.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = (wv_a7.1[i0 as usize]).wrapping_add(wv_b7.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a7.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = (wv_a7.1[i0 as usize]).wrapping_add(z.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a7.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        let wv_a8: (&mut [u64], &mut [u64]) = r30.1.split_at_mut(0usize);
        let wv_b8: (&mut [u64], &mut [u64]) = wv_a7.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = wv_a8.1[i0 as usize] ^ wv_b8.1[i0 as usize];
            let os: (&mut [u64], &mut [u64]) = wv_a8.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        let r15: &mut [u64] = wv_a8.1;
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = r15[i0 as usize];
            let x13: u64 = x12.wrapping_shr(32u32) | x12.wrapping_shl(32u32);
            let os: (&mut [u64], &mut [u64]) = r15.split_at_mut(0usize);
            os.1[i0 as usize] = x13
        });
        let wv_a9: (&mut [u64], &mut [u64]) = r20.1.split_at_mut(0usize);
        let wv_b9: (&mut [u64], &mut [u64]) = wv_a8.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = (wv_a9.1[i0 as usize]).wrapping_add(wv_b9.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a9.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        let wv_a10: (&mut [u64], &mut [u64]) = wv_b7.1.split_at_mut(0usize);
        let wv_b10: (&mut [u64], &mut [u64]) = wv_a9.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = wv_a10.1[i0 as usize] ^ wv_b10.1[i0 as usize];
            let os: (&mut [u64], &mut [u64]) = wv_a10.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        let r16: &mut [u64] = wv_a10.1;
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = r16[i0 as usize];
            let x13: u64 = x12.wrapping_shr(24u32) | x12.wrapping_shl(40u32);
            let os: (&mut [u64], &mut [u64]) = r16.split_at_mut(0usize);
            os.1[i0 as usize] = x13
        });
        let wv_a11: (&mut [u64], &mut [u64]) = wv_b8.1.split_at_mut(0usize);
        let wv_b11: (&mut [u64], &mut [u64]) = wv_a10.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = (wv_a11.1[i0 as usize]).wrapping_add(wv_b11.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a11.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = (wv_a11.1[i0 as usize]).wrapping_add(w.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a11.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        let wv_a12: (&mut [u64], &mut [u64]) = wv_b9.1.split_at_mut(0usize);
        let wv_b12: (&[u64], &[u64]) = wv_a11.1.split_at(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = wv_a12.1[i0 as usize] ^ wv_b12.1[i0 as usize];
            let os: (&mut [u64], &mut [u64]) = wv_a12.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        let r17: &mut [u64] = wv_a12.1;
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = r17[i0 as usize];
            let x13: u64 = x12.wrapping_shr(16u32) | x12.wrapping_shl(48u32);
            let os: (&mut [u64], &mut [u64]) = r17.split_at_mut(0usize);
            os.1[i0 as usize] = x13
        });
        let wv_a13: (&mut [u64], &mut [u64]) = wv_b10.1.split_at_mut(0usize);
        let wv_b13: (&mut [u64], &mut [u64]) = wv_a12.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = (wv_a13.1[i0 as usize]).wrapping_add(wv_b13.1[i0 as usize]);
            let os: (&mut [u64], &mut [u64]) = wv_a13.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        let wv_a14: (&mut [u64], &mut [u64]) = wv_b11.1.split_at_mut(0usize);
        let wv_b14: (&mut [u64], &mut [u64]) = wv_a13.1.split_at_mut(0usize);
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = wv_a14.1[i0 as usize] ^ wv_b14.1[i0 as usize];
            let os: (&mut [u64], &mut [u64]) = wv_a14.1.split_at_mut(0usize);
            os.1[i0 as usize] = x12
        });
        let r18: &mut [u64] = wv_a14.1;
        krml::unroll_for!(4, i0, 0u32, 1u32, {
            let x12: u64 = r18[i0 as usize];
            let x13: u64 = x12.wrapping_shr(63u32) | x12.wrapping_shl(1u32);
            let os: (&mut [u64], &mut [u64]) = r18.split_at_mut(0usize);
            os.1[i0 as usize] = x13
        });
        let r19: (&mut [u64], &mut [u64]) = wv_a14.1.split_at_mut(0usize);
        let r21: (&mut [u64], &mut [u64]) = wv_b14.1.split_at_mut(0usize);
        let r31: (&mut [u64], &mut [u64]) = wv_b13.1.split_at_mut(0usize);
        let r113: &mut [u64] = r19.1;
        let x02: u64 = r113[3usize];
        let x12: u64 = r113[0usize];
        let x22: u64 = r113[1usize];
        let x32: u64 = r113[2usize];
        r113[0usize] = x02;
        r113[1usize] = x12;
        r113[2usize] = x22;
        r113[3usize] = x32;
        let r114: &mut [u64] = r21.1;
        let x03: u64 = r114[2usize];
        let x13: u64 = r114[3usize];
        let x23: u64 = r114[0usize];
        let x33: u64 = r114[1usize];
        r114[0usize] = x03;
        r114[1usize] = x13;
        r114[2usize] = x23;
        r114[3usize] = x33;
        let r115: &mut [u64] = r31.1;
        let x04: u64 = r115[1usize];
        let x14: u64 = r115[2usize];
        let x24: u64 = r115[3usize];
        let x34: u64 = r115[0usize];
        r115[0usize] = x04;
        r115[1usize] = x14;
        r115[2usize] = x24;
        r115[3usize] = x34
    });
    let s0: (&mut [u64], &mut [u64]) = hash.split_at_mut(0usize);
    let s1: (&mut [u64], &mut [u64]) = s0.1.split_at_mut(4usize);
    let r0: (&[u64], &[u64]) = wv3.0.split_at(0usize);
    let r1: (&[u64], &[u64]) = r0.1.split_at(4usize);
    let r2: (&[u64], &[u64]) = r1.1.split_at(4usize);
    let r3: (&[u64], &[u64]) = wv3.1.split_at(0usize);
    krml::unroll_for!(4, i, 0u32, 1u32, {
        let x: u64 = s1.0[i as usize] ^ r1.0[i as usize];
        let os: (&mut [u64], &mut [u64]) = s1.0.split_at_mut(0usize);
        os.1[i as usize] = x
    });
    krml::unroll_for!(4, i, 0u32, 1u32, {
        let x: u64 = s1.0[i as usize] ^ r2.1[i as usize];
        let os: (&mut [u64], &mut [u64]) = s1.0.split_at_mut(0usize);
        os.1[i as usize] = x
    });
    krml::unroll_for!(4, i, 0u32, 1u32, {
        let x: u64 = s1.1[i as usize] ^ r2.0[i as usize];
        let os: (&mut [u64], &mut [u64]) = s1.1.split_at_mut(0usize);
        os.1[i as usize] = x
    });
    krml::unroll_for!(4, i, 0u32, 1u32, {
        let x: u64 = s1.1[i as usize] ^ r3.1[i as usize];
        let os: (&mut [u64], &mut [u64]) = s1.1.split_at_mut(0usize);
        os.1[i as usize] = x
    })
}

pub(crate) fn init(hash: &mut [u64], kk: u32, nn: u32) {
    let salt: [u8; 16] = [0u8; 16usize];
    let personal: [u8; 16] = [0u8; 16usize];
    let p: super::hash_blake2b::blake2_params = super::hash_blake2b::blake2_params {
        digest_length: 64u8,
        key_length: 0u8,
        fanout: 1u8,
        depth: 1u8,
        leaf_length: 0u32,
        node_offset: 0u64,
        node_depth: 0u8,
        inner_length: 0u8,
        salt: &salt,
        personal: &personal,
    };
    let mut tmp: [u64; 8] = [0u64; 8usize];
    let r0: (&mut [u64], &mut [u64]) = hash.split_at_mut(0usize);
    let r1: (&mut [u64], &mut [u64]) = r0.1.split_at_mut(4usize);
    let r2: (&mut [u64], &mut [u64]) = r1.1.split_at_mut(4usize);
    let r3: (&mut [u64], &mut [u64]) = r2.1.split_at_mut(4usize);
    let iv0: u64 = (&super::impl_blake2_constants::ivTable_B)[0usize];
    let iv1: u64 = (&super::impl_blake2_constants::ivTable_B)[1usize];
    let iv2: u64 = (&super::impl_blake2_constants::ivTable_B)[2usize];
    let iv3: u64 = (&super::impl_blake2_constants::ivTable_B)[3usize];
    let iv4: u64 = (&super::impl_blake2_constants::ivTable_B)[4usize];
    let iv5: u64 = (&super::impl_blake2_constants::ivTable_B)[5usize];
    let iv6: u64 = (&super::impl_blake2_constants::ivTable_B)[6usize];
    let iv7: u64 = (&super::impl_blake2_constants::ivTable_B)[7usize];
    r3.0[0usize] = iv0;
    r3.0[1usize] = iv1;
    r3.0[2usize] = iv2;
    r3.0[3usize] = iv3;
    r3.1[0usize] = iv4;
    r3.1[1usize] = iv5;
    r3.1[2usize] = iv6;
    r3.1[3usize] = iv7;
    let kk1: u8 = kk as u8;
    let nn1: u8 = nn as u8;
    let uu____0: (&mut [u64], &mut [u64]) = tmp.split_at_mut(4usize);
    krml::unroll_for!(2, i, 0u32, 1u32, {
        let bj: &[u8] = &p.salt[i.wrapping_mul(8u32) as usize..];
        let u: u64 = lowstar::endianness::load64_le(bj);
        let r: u64 = u;
        let x: u64 = r;
        let os: (&mut [u64], &mut [u64]) = uu____0.1.split_at_mut(0usize);
        os.1[i as usize] = x
    });
    let uu____1: (&mut [u64], &mut [u64]) = uu____0.1.split_at_mut(2usize);
    krml::unroll_for!(2, i, 0u32, 1u32, {
        let bj: &[u8] = &p.personal[i.wrapping_mul(8u32) as usize..];
        let u: u64 = lowstar::endianness::load64_le(bj);
        let r: u64 = u;
        let x: u64 = r;
        let os: (&mut [u64], &mut [u64]) = uu____1.1.split_at_mut(0usize);
        os.1[i as usize] = x
    });
    (&mut tmp)[0usize] = nn1 as u64
        ^ ((kk1 as u64).wrapping_shl(8u32)
            ^ ((p.fanout as u64).wrapping_shl(16u32)
                ^ ((p.depth as u64).wrapping_shl(24u32)
                    ^ (p.leaf_length as u64).wrapping_shl(32u32))));
    (&mut tmp)[1usize] = p.node_offset;
    (&mut tmp)[2usize] = p.node_depth as u64 ^ (p.inner_length as u64).wrapping_shl(8u32);
    (&mut tmp)[3usize] = 0u64;
    let tmp0: u64 = (&tmp)[0usize];
    let tmp1: u64 = (&tmp)[1usize];
    let tmp2: u64 = (&tmp)[2usize];
    let tmp3: u64 = (&tmp)[3usize];
    let tmp4: u64 = (&tmp)[4usize];
    let tmp5: u64 = (&tmp)[5usize];
    let tmp6: u64 = (&tmp)[6usize];
    let tmp7: u64 = (&tmp)[7usize];
    let iv0·: u64 = iv0 ^ tmp0;
    let iv1·: u64 = iv1 ^ tmp1;
    let iv2·: u64 = iv2 ^ tmp2;
    let iv3·: u64 = iv3 ^ tmp3;
    let iv4·: u64 = iv4 ^ tmp4;
    let iv5·: u64 = iv5 ^ tmp5;
    let iv6·: u64 = iv6 ^ tmp6;
    let iv7·: u64 = iv7 ^ tmp7;
    r1.0[0usize] = iv0·;
    r1.0[1usize] = iv1·;
    r1.0[2usize] = iv2·;
    r1.0[3usize] = iv3·;
    r2.0[0usize] = iv4·;
    r2.0[1usize] = iv5·;
    r2.0[2usize] = iv6·;
    r2.0[3usize] = iv7·
}

fn update_key(wv: &mut [u64], hash: &mut [u64], kk: u32, k: &[u8], ll: u32) {
    let lb: fstar::uint128::uint128 = fstar::uint128::uint64_to_uint128(128u32 as u64);
    let mut b: [u8; 128] = [0u8; 128usize];
    ((&mut b)[0usize..kk as usize]).copy_from_slice(&k[0usize..kk as usize]);
    if ll == 0u32 {
        super::hash_blake2b::update_block(wv, hash, true, false, lb, &b)
    } else {
        super::hash_blake2b::update_block(wv, hash, false, false, lb, &b)
    };
    lib::memzero0::memzero::<u8>(&mut b, 128u32)
}

pub(crate) fn update_multi(
    len: u32,
    wv: &mut [u64],
    hash: &mut [u64],
    prev: fstar::uint128::uint128,
    blocks: &[u8],
    nb: u32,
) {
    lowstar::ignore::ignore::<u32>(len);
    for i in 0u32..nb {
        let totlen: fstar::uint128::uint128 = fstar::uint128::add_mod(
            prev,
            fstar::uint128::uint64_to_uint128(i.wrapping_add(1u32).wrapping_mul(128u32) as u64),
        );
        let b: (&[u8], &[u8]) = blocks.split_at(i.wrapping_mul(128u32) as usize);
        super::hash_blake2b::update_block(wv, hash, false, false, totlen, b.1)
    }
}

pub(crate) fn update_last(
    len: u32,
    wv: &mut [u64],
    hash: &mut [u64],
    last_node: bool,
    prev: fstar::uint128::uint128,
    rem: u32,
    d: &[u8],
) {
    let mut b: [u8; 128] = [0u8; 128usize];
    let last: (&[u8], &[u8]) = d.split_at(len.wrapping_sub(rem) as usize);
    ((&mut b)[0usize..rem as usize]).copy_from_slice(&last.1[0usize..rem as usize]);
    let totlen: fstar::uint128::uint128 =
        fstar::uint128::add_mod(prev, fstar::uint128::uint64_to_uint128(len as u64));
    super::hash_blake2b::update_block(wv, hash, true, last_node, totlen, &b);
    lib::memzero0::memzero::<u8>(&mut b, 128u32)
}

fn update_blocks(
    len: u32,
    wv: &mut [u64],
    hash: &mut [u64],
    prev: fstar::uint128::uint128,
    blocks: &[u8],
) {
    let nb: u32 = len.wrapping_div(128u32);
    let rem: u32 = len.wrapping_rem(128u32);
    let nb0: u32 = if rem == 0u32 && nb > 0u32 {
        nb.wrapping_sub(1u32)
    } else {
        nb
    };
    let rem0: u32 = if rem == 0u32 && nb > 0u32 {
        128u32
    } else {
        rem
    };
    super::hash_blake2b::update_multi(len, wv, hash, prev, blocks, nb0);
    super::hash_blake2b::update_last(len, wv, hash, false, prev, rem0, blocks)
}

#[inline]
fn update(wv: &mut [u64], hash: &mut [u64], kk: u32, k: &[u8], ll: u32, d: &[u8]) {
    let lb: fstar::uint128::uint128 = fstar::uint128::uint64_to_uint128(128u32 as u64);
    if kk > 0u32 {
        super::hash_blake2b::update_key(wv, hash, kk, k, ll);
        if ll != 0u32 {
            super::hash_blake2b::update_blocks(ll, wv, hash, lb, d)
        }
    } else {
        super::hash_blake2b::update_blocks(
            ll,
            wv,
            hash,
            fstar::uint128::uint64_to_uint128(0u32 as u64),
            d,
        )
    }
}

pub(crate) fn finish(nn: u32, output: &mut [u8], hash: &[u64]) {
    let mut b: [u8; 64] = [0u8; 64usize];
    let first: (&mut [u8], &mut [u8]) = b.split_at_mut(0usize);
    let second: (&mut [u8], &mut [u8]) = first.1.split_at_mut(32usize);
    let row0: (&[u64], &[u64]) = hash.split_at(0usize);
    let row1: (&[u64], &[u64]) = row0.1.split_at(4usize);
    krml::unroll_for!(
        4,
        i,
        0u32,
        1u32,
        lowstar::endianness::store64_le(
            &mut second.0[i.wrapping_mul(8u32) as usize..],
            row1.0[i as usize]
        )
    );
    krml::unroll_for!(
        4,
        i,
        0u32,
        1u32,
        lowstar::endianness::store64_le(
            &mut second.1[i.wrapping_mul(8u32) as usize..],
            row1.1[i as usize]
        )
    );
    lowstar::ignore::ignore::<&[u8]>(&b);
    let r#final: (&[u8], &[u8]) = b.split_at(0usize);
    (output[0usize..nn as usize]).copy_from_slice(&r#final.1[0usize..nn as usize]);
    lib::memzero0::memzero::<u8>(&mut b, 64u32)
}

pub const block_bytes: u32 = 128u32;

pub const out_bytes: u32 = 64u32;

pub const key_bytes: u32 = 64u32;

pub const salt_bytes: u32 = 16u32;

/**
Write the BLAKE2b digest of message `input` using key `key` into `output`.

@param output Pointer to `output_len` bytes of memory where the digest is written to.
@param output_len Length of the to-be-generated digest with 1 <= `output_len` <= 64.
@param input Pointer to `input_len` bytes of memory where the input message is read from.
@param input_len Length of the input message.
@param key Pointer to `key_len` bytes of memory where the key is read from.
@param key_len Length of the key. Can be 0.
*/
pub fn hash_with_key(
    output: &mut [u8],
    output_len: u32,
    input: &[u8],
    input_len: u32,
    key: &[u8],
    key_len: u32,
) {
    let mut b: [u64; 16] = [0u64; 16usize];
    let mut b1: [u64; 16] = [0u64; 16usize];
    super::hash_blake2b::init(&mut b, key_len, output_len);
    super::hash_blake2b::update(&mut b1, &mut b, key_len, key, input_len, input);
    super::hash_blake2b::finish(output_len, output, &b);
    lib::memzero0::memzero::<u64>(&mut b1, 16u32);
    lib::memzero0::memzero::<u64>(&mut b, 16u32)
}
