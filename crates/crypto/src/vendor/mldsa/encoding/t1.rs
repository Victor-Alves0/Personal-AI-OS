use crate::vendor::mldsa::{helper::cloop, polynomial::PolynomialRingElement, simd::traits::Operations};

// Each coefficient takes up 10 bits.

#[inline(always)]
pub(crate) fn serialize<SIMDUnit: Operations>(
    re: &PolynomialRingElement<SIMDUnit>,
    serialized: &mut [u8], // len RING_ELEMENT_OF_T1S_SIZE
) {
    const OUTPUT_BYTES_PER_SIMD_UNIT: usize = 10;

    cloop! {
        for (i, simd_unit) in re.simd_units.iter().enumerate() {
            SIMDUnit::t1_serialize(simd_unit, &mut serialized[i * OUTPUT_BYTES_PER_SIMD_UNIT..(i + 1) * OUTPUT_BYTES_PER_SIMD_UNIT]);
        }
    }
}

pub(crate) fn deserialize<SIMDUnit: Operations>(
    serialized: &[u8],
    result: &mut PolynomialRingElement<SIMDUnit>,
) {
    const WINDOW: usize = 10;
    for i in 0..result.simd_units.len() {
        SIMDUnit::t1_deserialize(
            &serialized[i * WINDOW..(i + 1) * WINDOW],
            &mut result.simd_units[i],
        );
    }
}

