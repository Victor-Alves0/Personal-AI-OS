use crate::vendor::mldsa::{polynomial::PolynomialRingElement, simd::traits::Operations};

#[inline(always)]
pub(crate) fn ntt<SIMDUnit: Operations>(re: &mut PolynomialRingElement<SIMDUnit>) {
    SIMDUnit::ntt(&mut re.simd_units);
}

#[inline(always)]
pub(crate) fn invert_ntt_montgomery<SIMDUnit: Operations>(
    re: &mut PolynomialRingElement<SIMDUnit>,
) {
    SIMDUnit::invert_ntt_montgomery(&mut re.simd_units);
}

#[inline(always)]
pub(crate) fn ntt_multiply_montgomery<SIMDUnit: Operations>(
    lhs: &mut PolynomialRingElement<SIMDUnit>,
    rhs: &PolynomialRingElement<SIMDUnit>,
) {
    for i in 0..lhs.simd_units.len() {
        SIMDUnit::montgomery_multiply(&mut lhs.simd_units[i], &rhs.simd_units[i]);
    }
}

