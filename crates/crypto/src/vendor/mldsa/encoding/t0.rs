// ---------------------------------------------------------------------------
// Functions for serializing and deserializing the ring element t0.
// ---------------------------------------------------------------------------

use crate::vendor::mldsa::{
    constants::RING_ELEMENT_OF_T0S_SIZE, helper::cloop, ntt::ntt,
    polynomial::PolynomialRingElement, simd::traits::Operations,
};

const OUTPUT_BYTES_PER_SIMD_UNIT: usize = 13;

#[inline(always)]
pub(crate) fn serialize<SIMDUnit: Operations>(
    re: &PolynomialRingElement<SIMDUnit>,
    serialized: &mut [u8], // RING_ELEMENT_OF_T0S_SIZE
) {
    cloop! {
        for (i, simd_unit) in re.simd_units.iter().enumerate() {
            SIMDUnit::t0_serialize(simd_unit, &mut serialized[i * OUTPUT_BYTES_PER_SIMD_UNIT..(i + 1) * OUTPUT_BYTES_PER_SIMD_UNIT]);
        }
    }
}

#[inline(always)]
fn deserialize<SIMDUnit: Operations>(
    serialized: &[u8],
    result: &mut PolynomialRingElement<SIMDUnit>,
) {
    for i in 0..result.simd_units.len() {
        SIMDUnit::t0_deserialize(
            &serialized[i * OUTPUT_BYTES_PER_SIMD_UNIT..(i + 1) * OUTPUT_BYTES_PER_SIMD_UNIT],
            &mut result.simd_units[i],
        );
    }
}

#[inline(always)]
pub(crate) fn deserialize_to_vector_then_ntt<SIMDUnit: Operations>(
    serialized: &[u8],
    ring_elements: &mut [PolynomialRingElement<SIMDUnit>],
) {
    cloop! {
        for (i, bytes) in serialized.chunks_exact(RING_ELEMENT_OF_T0S_SIZE).enumerate() {
            deserialize::<SIMDUnit>(bytes, &mut ring_elements[i]);
            ntt(&mut ring_elements[i]);
        }
    }
}

