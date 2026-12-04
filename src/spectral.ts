/**
 * Lossless spectral display/input conversion between canonical nanometres (nm),
 * micrometres (µm), and vacuum wavenumber (cm⁻¹).
 *
 * The Rust optical core and saved JSON files always store wavelengths in nm
 * within [100, 20000] nm; this module is strictly a UI presentation/input layer.
 */
import type { SpectralUnit } from './preferences';

export const SPECTRAL_UNITS: readonly SpectralUnit[] = ['nm', 'um', 'cm-1'] as const;
export const MIN_WAVELENGTH_NM = 100;
export const MAX_WAVELENGTH_NM = 20000;

export function spectralUnitLabel(unit: SpectralUnit): string {
    switch (unit) {
        case 'nm':
            return 'nm';
        case 'um':
            return 'µm';
        case 'cm-1':
            return 'cm⁻¹';
    }
}

export function nmToSpectral(nm: number, unit: SpectralUnit): number {
    if (!Number.isFinite(nm) || nm <= 0) return NaN;
    switch (unit) {
        case 'nm':
            return nm;
        case 'um':
            return nm / 1000;
        case 'cm-1':
            return 1e7 / nm;
    }
}

export function spectralToNm(value: number, unit: SpectralUnit): number {
    if (!Number.isFinite(value) || value <= 0) return NaN;
    switch (unit) {
        case 'nm':
            return value;
        case 'um':
            return value * 1000;
        case 'cm-1':
            return 1e7 / value;
    }
}

/** Valid min/max numeric range in the chosen display unit. */
export function spectralBounds(unit: SpectralUnit): [number, number] {
    switch (unit) {
        case 'nm':
            return [MIN_WAVELENGTH_NM, MAX_WAVELENGTH_NM];
        case 'um':
            return [MIN_WAVELENGTH_NM / 1000, MAX_WAVELENGTH_NM / 1000];
        case 'cm-1':
            return [1e7 / MAX_WAVELENGTH_NM, 1e7 / MIN_WAVELENGTH_NM];
    }
}

export function formatSpectralNumber(nm: number, unit: SpectralUnit, decimals?: number): string {
    const v = nmToSpectral(nm, unit);
    if (!Number.isFinite(v)) return '—';
    const d = decimals ?? (unit === 'um' ? 4 : unit === 'cm-1' ? 1 : 2);
    const fixed = Number(v.toFixed(d));
    return String(Object.is(fixed, -0) ? 0 : fixed);
}

export function formatSpectral(nm: number, unit: SpectralUnit, decimals?: number): string {
    return `${formatSpectralNumber(nm, unit, decimals)} ${spectralUnitLabel(unit)}`;
}

/** Format a wavelength interval [minNm, maxNm] in ascending order in the target unit. */
export function formatSpectralRange(
    minNm: number,
    maxNm: number,
    unit: SpectralUnit,
    decimals?: number,
): string {
    const a = nmToSpectral(minNm, unit);
    const b = nmToSpectral(maxNm, unit);
    if (!Number.isFinite(a) || !Number.isFinite(b)) return '—';
    const [loNm, hiNm] = a <= b ? [minNm, maxNm] : [maxNm, minNm];
    return `${formatSpectralNumber(loNm, unit, decimals)}–${formatSpectralNumber(hiNm, unit, decimals)} ${spectralUnitLabel(unit)}`;
}
