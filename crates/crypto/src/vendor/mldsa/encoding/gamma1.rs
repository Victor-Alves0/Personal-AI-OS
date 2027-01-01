use crate::vendor::mldsa::{helper::cloop, polynomial::PolynomialRingElement, simd::traits::Operations};

#[inline(always)]
pub(crate) fn serialize<SIMDUnit: Operations>(
    re: &PolynomialRingElement<SIMDUnit>,
    serialized: &mut [u8], // OUTPUT_BYTES
    gamma1_exponent: usize,
) {
    cloop! {
        for (i, simd_unit) in re.simd_units.iter().enumerate() {
            SIMDUnit::gamma1_serialize(
                simd_unit,
                &mut serialized[i * (gamma1_exponent + 1)..(i + 1) * (gamma1_exponent + 1)],
                gamma1_exponent
            );
        }
    }
    ()
}

#[inline(always)]
pub(crate) fn deserialize<SIMDUnit: Operations>(
    gamma1_exponent: usize,
    serialized: &[u8],
    result: &mut PolynomialRingElement<SIMDUnit>,
) {
    for i in 0..result.simd_units.len() {
        SIMDUnit::gamma1_deserialize(
            &serialized[i * (gamma1_exponent + 1)..(i + 1) * (gamma1_exponent + 1)],
            &mut result.simd_units[i],
            gamma1_exponent,
        );
    }
    ()
}

