use crate::vendor::mldsa::{helper::cloop, polynomial::PolynomialRingElement, simd::traits::Operations};

#[inline(always)]
fn serialize<SIMDUnit: Operations>(re: &PolynomialRingElement<SIMDUnit>, serialized: &mut [u8]) {
    let output_bytes_per_simd_unit = serialized.len() / (8 * 4);

    cloop! {
        for (i, simd_unit) in re.simd_units.iter().enumerate() {
            SIMDUnit::commitment_serialize(
                simd_unit,
                &mut serialized[i * output_bytes_per_simd_unit..(i + 1) * output_bytes_per_simd_unit],
            );
        }
    }
}

#[inline(always)]
pub(crate) fn serialize_vector<SIMDUnit: Operations>(
    ring_element_size: usize,
    vector: &[PolynomialRingElement<SIMDUnit>],
    serialized: &mut [u8],
) {
    let mut offset: usize = 0;

    cloop! {
        for ring_element in vector.iter() {
            serialize::<SIMDUnit>(ring_element, &mut serialized[offset..offset + ring_element_size]);
            offset += ring_element_size;
        }
    }
}

