use crate::vendor::mldsa::simd::portable::vector_type::Coefficients;

#[inline(always)]
fn serialize_4(simd_unit: &Coefficients, serialized: &mut [u8]) {
    let coefficient0 = simd_unit.values[0] as u8;
    let coefficient1 = simd_unit.values[1] as u8;
    let coefficient2 = simd_unit.values[2] as u8;
    let coefficient3 = simd_unit.values[3] as u8;
    let coefficient4 = simd_unit.values[4] as u8;
    let coefficient5 = simd_unit.values[5] as u8;
    let coefficient6 = simd_unit.values[6] as u8;
    let coefficient7 = simd_unit.values[7] as u8;

    let byte0 = (coefficient1 << 4) | coefficient0;
    let byte1 = (coefficient3 << 4) | coefficient2;
    let byte2 = (coefficient5 << 4) | coefficient4;
    let byte3 = (coefficient7 << 4) | coefficient6;

    serialized[0] = byte0;
    serialized[1] = byte1;
    serialized[2] = byte2;
    serialized[3] = byte3;
}

#[inline(always)]
pub fn serialize_6(simd_unit: &Coefficients, serialized: &mut [u8]) {
    // The commitment has coefficients in [0,43] => each coefficient occupies
    // 6 bits.

    let coefficient0 = simd_unit.values[0] as u8;
    let coefficient1 = simd_unit.values[1] as u8;
    let coefficient2 = simd_unit.values[2] as u8;
    let coefficient3 = simd_unit.values[3] as u8;
    let coefficient4 = simd_unit.values[4] as u8;
    let coefficient5 = simd_unit.values[5] as u8;
    let coefficient6 = simd_unit.values[6] as u8;
    let coefficient7 = simd_unit.values[7] as u8;

    let byte0 = (coefficient1 << 6) | coefficient0;
    let byte1 = (coefficient2 << 4) | coefficient1 >> 2;
    let byte2 = (coefficient3 << 2) | coefficient2 >> 4;
    let byte3 = (coefficient5 << 6) | coefficient4;
    let byte4 = (coefficient6 << 4) | coefficient5 >> 2;
    let byte5 = (coefficient7 << 2) | coefficient6 >> 4;

    serialized[0] = byte0;
    serialized[1] = byte1;
    serialized[2] = byte2;
    serialized[3] = byte3;
    serialized[4] = byte4;
    serialized[5] = byte5;
}

#[inline(always)]
pub(in crate::vendor::mldsa::simd::portable) fn serialize(simd_unit: &Coefficients, serialized: &mut [u8]) {
    match serialized.len() as u8 {
        4 => serialize_4(simd_unit, serialized),
        6 => serialize_6(simd_unit, serialized),
        _ => unreachable!(),
    }
}
