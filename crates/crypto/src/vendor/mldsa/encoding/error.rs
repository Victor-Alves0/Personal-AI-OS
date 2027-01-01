// Functions for serializing and deserializing an error ring element.

use crate::vendor::mldsa::{
    constants::Eta, helper::cloop, ntt::ntt, polynomial::PolynomialRingElement,
    simd::traits::Operations,
};

#[inline(always)]
pub(crate) fn serialize<SIMDUnit: Operations>(
    eta: Eta,
    re: &PolynomialRingElement<SIMDUnit>,
    serialized: &mut [u8], // OUTPUT_SIZE
) {
    let output_bytes_per_simd_unit = chunk_size(eta);

    cloop! {
        for (i, simd_unit) in re.simd_units.iter().enumerate() {
            SIMDUnit::error_serialize(eta,
                    simd_unit,
                    &mut serialized[i * output_bytes_per_simd_unit..(i + 1) * output_bytes_per_simd_unit]
                );
        }
    }
}

#[inline(always)]
fn chunk_size(eta: Eta) -> usize {
    match eta {
        Eta::Two => 3,
        Eta::Four => 4,
    }
}

#[inline(always)]
fn deserialize<SIMDUnit: Operations>(
    eta: Eta,
    serialized: &[u8],
    result: &mut PolynomialRingElement<SIMDUnit>,
) {
    let chunk_size = chunk_size(eta);

    for i in 0..result.simd_units.len() {
        SIMDUnit::error_deserialize(
            eta,
            &serialized[i * chunk_size..(i + 1) * chunk_size],
            &mut result.simd_units[i],
        );
    }
}

#[inline(always)]
pub(crate) fn deserialize_to_vector_then_ntt<SIMDUnit: Operations>(
    eta: Eta,
    ring_element_size: usize,
    serialized: &[u8],
    ring_elements: &mut [PolynomialRingElement<SIMDUnit>],
) {
    cloop! {
        for (i, bytes) in serialized.chunks_exact(ring_element_size).enumerate() {
            deserialize::<SIMDUnit>(eta, bytes, &mut ring_elements[i]);
            ntt(&mut ring_elements[i]);
        }
    }
}

