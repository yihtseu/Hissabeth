import { describe, expect, it } from 'vitest';
import {
    formatSpectral,
    formatSpectralRange,
    nmToSpectral,
    spectralBounds,
    spectralToNm,
} from './spectral';

describe('spectral unit conversions', () => {
    it('round-trips nm <-> um <-> cm-1 accurately', () => {
        for (const nm of [193, 532, 587.5618, 1064, 3448.275862, 10600]) {
            expect(spectralToNm(nmToSpectral(nm, 'nm'), 'nm')).toBeCloseTo(nm, 10);
            expect(spectralToNm(nmToSpectral(nm, 'um'), 'um')).toBeCloseTo(nm, 10);
            expect(spectralToNm(nmToSpectral(nm, 'cm-1'), 'cm-1')).toBeCloseTo(nm, 8);
        }
    });

    it('computes textbook IR wavenumber values', () => {
        expect(nmToSpectral(10000, 'cm-1')).toBeCloseTo(1000, 10);
        expect(nmToSpectral(1000, 'um')).toBeCloseTo(1, 10);
        expect(spectralToNm(2500, 'cm-1')).toBeCloseTo(4000, 10);
        expect(spectralBounds('cm-1')).toEqual([500, 100000]);
    });

    it('formats ranges in ascending order even for inverse wavenumber units', () => {
        expect(formatSpectral(532, 'nm')).toBe('532 nm');
        expect(formatSpectral(3500, 'um')).toBe('3.5 µm');
        expect(formatSpectralRange(3000, 4000, 'nm')).toBe('3000–4000 nm');
        // 4000 nm = 2500 cm⁻¹, 3000 nm = 3333.3 cm⁻¹ -> ascending in cm⁻¹
        expect(formatSpectralRange(3000, 4000, 'cm-1')).toBe('2500–3333.3 cm⁻¹');
    });

    it('rejects non-positive or non-finite inputs', () => {
        expect(Number.isNaN(nmToSpectral(0, 'cm-1'))).toBe(true);
        expect(Number.isNaN(spectralToNm(-10, 'um'))).toBe(true);
        expect(Number.isNaN(nmToSpectral(NaN, 'nm'))).toBe(true);
    });
});
