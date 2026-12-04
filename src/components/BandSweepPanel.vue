<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { getActivePinia } from 'pinia';
import { tr } from '../i18n';
import { fmt, type ChartSeries } from '../chart';
import { formatSpectral, nmToSpectral, spectralUnitLabel } from '../spectral';
import { usePreferencesStore } from '../stores/preferences';
import type { GaussianSweep } from '../types';
import type { BenchWavelengthSweep, Vec3 } from '../bench';
import LineChart from './LineChart.vue';
import GaussianProfileChart, { type ProfileCurve } from './GaussianProfileChart.vue';
import SpotOverlayDiagram, { type SpotEllipse } from './SpotOverlayDiagram.vue';
import ConeMatchDiagram, { type ConeRow } from './ConeMatchDiagram.vue';
import VerdictBanner, { type VerdictTone } from './VerdictBanner.vue';

const props = defineProps<{
    gaussianSweep?: GaussianSweep | null;
    benchSweep?: BenchWavelengthSweep | null;
}>();

const emit = defineEmits<{
    scrubSegments: [payload: { active: [Vec3, Vec3][]; reference: [Vec3, Vec3][] } | null];
}>();

const activePinia = getActivePinia();
const preferences = activePinia ? usePreferencesStore(activePinia) : null;
const spectralUnit = computed(() => preferences?.preferences.display.spectralUnit ?? 'nm');

const pointCount = computed(
    () => props.benchSweep?.points.length ?? props.gaussianSweep?.points.length ?? 0,
);
const defaultIndex = computed(
    () => props.benchSweep?.reference_index ?? props.gaussianSweep?.reference_index ?? 0,
);
const activeIndex = ref(0);
watch(
    () => [props.gaussianSweep, props.benchSweep],
    () => {
        activeIndex.value = defaultIndex.value;
    },
    { immediate: true },
);

const gPoint = computed(() => {
    const s = props.gaussianSweep;
    if (!s || !s.points.length) return null;
    return s.points[Math.min(activeIndex.value, s.points.length - 1)]!;
});
const bPoint = computed(() => {
    const s = props.benchSweep;
    if (!s || !s.points.length) return null;
    return s.points[Math.min(activeIndex.value, s.points.length - 1)]!;
});
const currentWavelengthNm = computed(
    () => bPoint.value?.wavelength_nm ?? gPoint.value?.wavelength_nm ?? 0,
);

watch(
    [() => props.benchSweep, activeIndex],
    () => {
        const s = props.benchSweep;
        if (!s || !s.points.length) {
            emit('scrubSegments', null);
            return;
        }
        const cur = s.points[Math.min(activeIndex.value, s.points.length - 1)]!;
        const refPt = s.points[Math.min(s.reference_index, s.points.length - 1)]!;
        emit('scrubSegments', { active: cur.segments, reference: refPt.segments });
    },
    { immediate: true },
);

type MetricId =
    | 'throughput'
    | 'coupling'
    | 'spotDiameter'
    | 'waistOffset'
    | 'shift'
    | 'fNumber'
    | 'clearance';

const metricOptions = computed<{ id: MetricId; label: string; unit: string }[]>(() => {
    const opts: { id: MetricId; label: string; unit: string }[] = [];
    if (props.gaussianSweep) {
        if (props.gaussianSweep.summary.coupling_efficiency) {
            opts.push({ id: 'coupling', label: tr('result.fiberEfficiency'), unit: '%' });
        }
        if (props.gaussianSweep.summary.slit_throughput) {
            opts.push({ id: 'throughput', label: tr('benchLab.couplingThroughput'), unit: '%' });
        }
        opts.push({ id: 'spotDiameter', label: tr('sweep.metricSpotDiameter'), unit: 'µm' });
        opts.push({ id: 'waistOffset', label: tr('result.gaussWaistOffset'), unit: 'mm' });
        if (props.gaussianSweep.summary.beam_f_number) {
            opts.push({ id: 'fNumber', label: tr('result.gaussBeamFNumber'), unit: '' });
        }
    } else if (props.benchSweep) {
        if (props.benchSweep.summary.slit_throughput) {
            opts.push({ id: 'throughput', label: tr('benchLab.couplingThroughput'), unit: '%' });
        }
        if (props.benchSweep.summary.spot_diameter_t_mm) {
            opts.push({ id: 'spotDiameter', label: tr('sweep.metricFootprint'), unit: 'µm' });
        }
        if (props.benchSweep.summary.centroid_shift_mag_mm) {
            opts.push({ id: 'shift', label: tr('sweep.metricShift'), unit: 'µm' });
        }
        if (props.benchSweep.summary.beam_f_number_min) {
            opts.push({ id: 'fNumber', label: tr('result.gaussBeamFNumber'), unit: '' });
        }
        if (props.benchSweep.summary.min_clearance_ratio) {
            opts.push({ id: 'clearance', label: tr('sweep.metricClearance'), unit: '×' });
        }
    }
    return opts;
});

const selectedMetric = ref<MetricId>('coupling');
watch(
    () => [props.gaussianSweep, props.benchSweep],
    () => {
        const first = metricOptions.value[0];
        if (first) selectedMetric.value = first.id;
    },
    { immediate: true },
);
watch(
    metricOptions,
    (opts) => {
        if (opts.length && !opts.some((o) => o.id === selectedMetric.value)) {
            selectedMetric.value = opts[0]!.id;
        }
    },
    { immediate: true },
);

const xAxisLabel = computed(
    () => `${tr('analysis.wavelength')} (${spectralUnitLabel(spectralUnit.value)})`,
);
const yAxisLabel = computed(() => {
    const opt = metricOptions.value.find((o) => o.id === selectedMetric.value);
    return opt ? (opt.unit ? `${opt.label} (${opt.unit})` : opt.label) : '';
});

function toDisplayX(nm: number): number {
    return nmToSpectral(nm, spectralUnit.value);
}

const activeX = computed(() =>
    currentWavelengthNm.value > 0 ? toDisplayX(currentWavelengthNm.value) : undefined,
);

const chartSeries = computed<ChartSeries[]>(() => {
    const unit = spectralUnit.value;
    if (props.gaussianSweep) {
        const pts = props.gaussianSweep.points.map((p) => {
            const x = nmToSpectral(p.wavelength_nm, unit);
            let y: number | null = null;
            switch (selectedMetric.value) {
                case 'coupling':
                    y = p.coupling_efficiency != null ? p.coupling_efficiency * 100 : null;
                    break;
                case 'throughput':
                    y = p.slit_throughput != null ? p.slit_throughput * 100 : null;
                    break;
                case 'spotDiameter':
                    y = p.image_radius_mm * 2000;
                    break;
                case 'waistOffset':
                    y = p.waist_offset_mm;
                    break;
                case 'fNumber':
                    y = p.beam_f_number ?? null;
                    break;
                default:
                    y = p.image_radius_mm * 2000;
            }
            return { x, y };
        });
        pts.sort((a, b) => a.x - b.x);
        return [{ label: yAxisLabel.value, color: 'var(--accent)', points: pts }];
    }
    if (props.benchSweep) {
        const pts = props.benchSweep.points.map((p) => {
            const x = nmToSpectral(p.wavelength_nm, unit);
            let y: number | null = null;
            switch (selectedMetric.value) {
                case 'throughput':
                    y = p.slit_throughput != null ? p.slit_throughput * 100 : null;
                    break;
                case 'spotDiameter':
                    y = p.footprint_diameters_mm ? p.footprint_diameters_mm[0] * 1000 : null;
                    break;
                case 'shift':
                    y = p.centroid_shift_mm
                        ? Math.hypot(p.centroid_shift_mm[0], p.centroid_shift_mm[1]) * 1000
                        : null;
                    break;
                case 'fNumber': {
                    const bf = p.beam_f_numbers;
                    y = bf
                        ? bf[0] != null && bf[1] != null
                            ? Math.min(bf[0], bf[1])
                            : (bf[0] ?? bf[1] ?? null)
                        : null;
                    break;
                }
                case 'clearance':
                    y = p.min_clearance_ratio ?? null;
                    break;
                default:
                    y = p.footprint_diameters_mm ? p.footprint_diameters_mm[0] * 1000 : null;
            }
            return { x, y };
        });
        pts.sort((a, b) => a.x - b.x);
        return [{ label: yAxisLabel.value, color: 'var(--accent)', points: pts }];
    }
    return [];
});

function onSelectX(xVal: number): void {
    const unit = spectralUnit.value;
    const pts = props.benchSweep?.points ?? props.gaussianSweep?.points ?? [];
    if (!pts.length) return;
    let best = 0;
    let bestDist = Infinity;
    for (let i = 0; i < pts.length; i++) {
        const d = Math.abs(nmToSpectral(pts[i]!.wavelength_nm, unit) - xVal);
        if (d < bestDist) {
            bestDist = d;
            best = i;
        }
    }
    activeIndex.value = best;
}

const verdict = computed<{ tone: VerdictTone; summary: string } | null>(() => {
    if (props.gaussianSweep && gPoint.value) {
        const s = props.gaussianSweep;
        const p = gPoint.value;
        const parts: string[] = [];
        if (p.coupling_efficiency != null && s.summary.coupling_efficiency) {
            parts.push(
                tr('sweep.verdictCoupling', {
                    cur: (p.coupling_efficiency * 100).toFixed(1),
                    min: (s.summary.coupling_efficiency.min * 100).toFixed(1),
                }),
            );
        } else if (p.slit_throughput != null && s.summary.slit_throughput) {
            parts.push(
                tr('sweep.verdictSlit', {
                    cur: (p.slit_throughput * 100).toFixed(1),
                    min: (s.summary.slit_throughput.min * 100).toFixed(1),
                }),
            );
        } else {
            parts.push(
                tr('sweep.verdictSpot', {
                    cur: fmt(p.image_radius_mm * 2000, 3),
                    min: fmt(s.summary.image_diameter_mm.min * 1000, 3),
                    max: fmt(s.summary.image_diameter_mm.max * 1000, 3),
                }),
            );
        }
        if (s.summary.overfilled_any) {
            parts.push(tr('sweep.verdictOverfill'));
        }
        return {
            tone: s.summary.overfilled_any ? 'warn' : 'ok',
            summary: parts.join(' '),
        };
    }
    if (props.benchSweep && bPoint.value) {
        const s = props.benchSweep;
        const p = bPoint.value;
        const parts: string[] = [];
        if (p.slit_throughput != null && s.summary.slit_throughput) {
            parts.push(
                tr('sweep.verdictSlit', {
                    cur: (p.slit_throughput * 100).toFixed(1),
                    min: (s.summary.slit_throughput.min * 100).toFixed(1),
                }),
            );
        } else if (p.footprint_diameters_mm && s.summary.spot_diameter_t_mm) {
            parts.push(
                tr('sweep.verdictSpot', {
                    cur: fmt(p.footprint_diameters_mm[0] * 1000, 3),
                    min: fmt(s.summary.spot_diameter_t_mm.min * 1000, 3),
                    max: fmt(s.summary.spot_diameter_t_mm.max * 1000, 3),
                }),
            );
        }
        if (s.summary.overfilled_any) parts.push(tr('sweep.verdictOverfill'));
        if (s.summary.off_axis_warning) {
            parts.push(
                tr('sweep.verdictOffAxis', { deg: s.summary.max_angular_offset_deg.toFixed(1) }),
            );
        }
        return {
            tone: s.summary.overfilled_any || s.summary.off_axis_warning ? 'warn' : 'ok',
            summary: parts.join(' '),
        };
    }
    return null;
});

// Synthesize exact axial w(z) profile at scrubbed wavelength for sequential GaussianSweep.
const gaussianAxialCurves = computed<ProfileCurve[]>(() => {
    const p = gPoint.value;
    if (!p) return [];
    const zr = Math.max(p.rayleigh_range_mm, 1e-9);
    const w0 = p.waist_mm;
    const z0 = p.waist_offset_mm;
    const lo = Math.min(0, z0 - zr);
    const hi = Math.max(0, z0 + zr);
    const pad = Math.max(hi - lo, 2 * zr) * 0.08;
    const a = lo - pad;
    const b = hi + pad;
    const points: { z_rel: number; radius: number }[] = [];
    for (let i = 0; i <= 64; i++) {
        const z = a + ((b - a) * i) / 64;
        points.push({ z_rel: z, radius: w0 * Math.hypot(1, (z - z0) / zr) });
    }
    return [
        {
            label: formatSpectral(p.wavelength_nm, spectralUnit.value),
            color: 'var(--accent)',
            points,
            waistOffset: z0,
            waistRadius: w0,
            rayleighRange: zr,
            radiusAtPlane: p.image_radius_mm,
        },
    ];
});

const spotOverlay = computed<{
    spots: SpotEllipse[];
    slit?: { width: number; height?: number; label?: string };
} | null>(() => {
    if (props.gaussianSweep && gPoint.value) {
        const s = props.gaussianSweep;
        const p = gPoint.value;
        const [rx, ry] = p.image_radii_xy_mm ?? [p.image_radius_mm, p.image_radius_mm];
        const spots: SpotEllipse[] = [];
        if (s.mode_field_diameter) {
            spots.push({
                label: tr('result.fiberSpotMode'),
                color: 'var(--muted)',
                rx: s.mode_field_diameter / 2,
                ry: s.mode_field_diameter / 2,
                dashed: true,
                fillOpacity: 0.05,
            });
        }
        spots.push({
            label: formatSpectral(p.wavelength_nm, spectralUnit.value),
            color: 'var(--accent)',
            rx,
            ry,
            cx: s.offset_mm,
            cy: 0,
            fillOpacity: 0.14,
        });
        const slit = s.slit_width_mm
            ? {
                  width: s.slit_width_mm,
                  label: `${fmt(s.slit_width_mm * 1000, 1)} µm`,
              }
            : undefined;
        return { spots, slit };
    }
    if (props.benchSweep && bPoint.value && bPoint.value.footprint_diameters_mm) {
        const s = props.benchSweep;
        const p = bPoint.value;
        const [dt, ds] = bPoint.value.footprint_diameters_mm;
        const [cx, cy] = p.local_hit_mm ?? [0, 0];
        const spots: SpotEllipse[] = [
            {
                label: formatSpectral(p.wavelength_nm, spectralUnit.value),
                color: 'var(--accent)',
                rx: dt / 2,
                ry: ds / 2,
                cx,
                cy,
                fillOpacity: 0.14,
            },
        ];
        const slit = s.slit_size_mm
            ? {
                  width: s.slit_size_mm[0],
                  height: s.slit_size_mm[1],
                  label: tr('benchLab.couplingSlitLabel', {
                      w: fmt(s.slit_size_mm[0], 3),
                      h: fmt(s.slit_size_mm[1], 3),
                  }),
              }
            : undefined;
        return { spots, slit };
    }
    return null;
});

const coneRows = computed<ConeRow[]>(() => {
    if (props.gaussianSweep && gPoint.value) {
        const af = props.gaussianSweep.acceptance_f_number;
        const bf = gPoint.value.beam_f_number;
        const st = gPoint.value.cone_status;
        if (af != null && bf != null && st) {
            return [
                {
                    axisLabel: tr('result.coneAxisRadial'),
                    beamFNumber: bf,
                    acceptanceFNumber: af,
                    status: st,
                },
            ];
        }
    }
    if (props.benchSweep && bPoint.value) {
        const af = props.benchSweep.acceptance_f_number;
        const bfs = bPoint.value.beam_f_numbers;
        const sts = bPoint.value.cone_status;
        if (af != null && bfs && sts) {
            const labels = [tr('benchLab.inPlaneAxis'), tr('benchLab.outPlaneAxis')];
            const out: ConeRow[] = [];
            for (let i = 0; i < 2; i++) {
                if (bfs[i] != null && sts[i]) {
                    out.push({
                        axisLabel: labels[i]!,
                        beamFNumber: bfs[i]!,
                        acceptanceFNumber: af,
                        status: sts[i]!,
                    });
                }
            }
            return out;
        }
    }
    return [];
});

interface SummaryRow {
    label: string;
    current: string;
    band: string;
}
function fmtBand(min: number, max: number, d = 3, unit = ''): string {
    const a = fmt(min, d);
    const b = fmt(max, d);
    const suffix = unit ? ` ${unit}` : '';
    return a === b ? `${a}${suffix}` : `${a} – ${b}${suffix}`;
}
function fmtPctBand(min: number, max: number): string {
    const a = (min * 100).toFixed(1);
    const b = (max * 100).toFixed(1);
    return a === b ? `${a}%` : `${a}% – ${b}%`;
}

const summaryRows = computed<SummaryRow[]>(() => {
    const rows: SummaryRow[] = [];
    if (props.gaussianSweep && gPoint.value) {
        const s = props.gaussianSweep.summary;
        const p = gPoint.value;
        rows.push({
            label: tr('sweep.metricSpotDiameter'),
            current: `${fmt(p.image_radius_mm * 2000, 3)} µm`,
            band: fmtBand(s.image_diameter_mm.min * 1000, s.image_diameter_mm.max * 1000, 3, 'µm'),
        });
        rows.push({
            label: tr('result.gaussWaistOffset'),
            current: `${fmt(p.waist_offset_mm, 3)} mm`,
            band: fmtBand(s.waist_offset_mm.min, s.waist_offset_mm.max, 3, 'mm'),
        });
        if (p.beam_f_number != null && s.beam_f_number) {
            rows.push({
                label: tr('result.gaussBeamFNumber'),
                current: `f/${p.beam_f_number.toFixed(2)}`,
                band: `f/${s.beam_f_number.min.toFixed(2)} – f/${s.beam_f_number.max.toFixed(2)}`,
            });
        }
        if (p.coupling_efficiency != null && s.coupling_efficiency) {
            rows.push({
                label: tr('result.fiberEfficiency'),
                current: `${(p.coupling_efficiency * 100).toFixed(1)}%`,
                band: fmtPctBand(s.coupling_efficiency.min, s.coupling_efficiency.max),
            });
        }
        if (p.slit_throughput != null && s.slit_throughput) {
            rows.push({
                label: tr('benchLab.couplingThroughput'),
                current: `${(p.slit_throughput * 100).toFixed(1)}%`,
                band: fmtPctBand(s.slit_throughput.min, s.slit_throughput.max),
            });
        }
    } else if (props.benchSweep && bPoint.value) {
        const s = props.benchSweep.summary;
        const p = bPoint.value;
        if (p.footprint_diameters_mm && s.spot_diameter_t_mm && s.spot_diameter_s_mm) {
            rows.push({
                label: tr('sweep.metricFootprint'),
                current: `${fmt(p.footprint_diameters_mm[0] * 1000, 3)} × ${fmt(p.footprint_diameters_mm[1] * 1000, 3)} µm`,
                band: `${fmtBand(s.spot_diameter_t_mm.min * 1000, s.spot_diameter_t_mm.max * 1000, 3)} × ${fmtBand(s.spot_diameter_s_mm.min * 1000, s.spot_diameter_s_mm.max * 1000, 3, 'µm')}`,
            });
        }
        if (p.centroid_shift_mm && s.centroid_shift_mag_mm) {
            const mag = Math.hypot(p.centroid_shift_mm[0], p.centroid_shift_mm[1]);
            rows.push({
                label: tr('sweep.metricShift'),
                current: `${fmt(mag * 1000, 3)} µm`,
                band: fmtBand(
                    s.centroid_shift_mag_mm.min * 1000,
                    s.centroid_shift_mag_mm.max * 1000,
                    3,
                    'µm',
                ),
            });
        }
        if (p.slit_throughput != null && s.slit_throughput) {
            rows.push({
                label: tr('benchLab.couplingThroughput'),
                current: `${(p.slit_throughput * 100).toFixed(1)}%`,
                band: fmtPctBand(s.slit_throughput.min, s.slit_throughput.max),
            });
        }
        if (p.min_clearance_ratio != null && s.min_clearance_ratio) {
            rows.push({
                label: tr('sweep.metricClearance'),
                current: `${p.min_clearance_ratio.toFixed(2)}×`,
                band: `${s.min_clearance_ratio.min.toFixed(2)} – ${s.min_clearance_ratio.max.toFixed(2)}×`,
            });
        }
    }
    return rows;
});
</script>

<template>
    <div v-if="pointCount > 0" class="sweep-panel">
        <VerdictBanner v-if="verdict" :tone="verdict.tone" :summary="verdict.summary" />

        <div class="sweep-bar">
            <label class="sweep-scrubber">
                <span>{{ tr('sweep.inspectWavelength') }}</span>
                <input
                    v-model.number="activeIndex"
                    type="range"
                    :min="0"
                    :max="Math.max(0, pointCount - 1)"
                    step="1"
                />
                <output>{{ formatSpectral(currentWavelengthNm, spectralUnit) }}</output>
            </label>
            <label v-if="metricOptions.length > 1" class="sweep-metric">
                <span>{{ tr('sweep.metric') }}</span>
                <select v-model="selectedMetric">
                    <option v-for="m in metricOptions" :key="m.id" :value="m.id">
                        {{ m.label }}
                    </option>
                </select>
            </label>
        </div>

        <LineChart
            :title="tr('sweep.curveTitle')"
            :series="chartSeries"
            :x-label="xAxisLabel"
            :y-label="yAxisLabel"
            :active-x="activeX"
            :interactive="true"
            @select-x="onSelectX"
        />

        <div class="sweep-viz-grid">
            <GaussianProfileChart
                v-if="gaussianAxialCurves.length"
                :title="tr('result.gaussProfileTitle')"
                :curves="gaussianAxialCurves"
                :x-label="tr('result.gaussProfileX')"
                :y-label="tr('result.gaussProfileY')"
                :plane-label="tr('result.gaussImagePlane')"
            />
            <SpotOverlayDiagram
                v-if="spotOverlay"
                :title="
                    spotOverlay.slit
                        ? tr('benchLab.couplingSlitTitle')
                        : tr('result.fiberSpotTitle')
                "
                :spots="spotOverlay.spots"
                :slit="spotOverlay.slit"
                :x-axis-label="props.benchSweep ? tr('benchLab.inPlaneAxis') : 'X'"
                :y-axis-label="props.benchSweep ? tr('benchLab.outPlaneAxis') : 'Y'"
            />
            <ConeMatchDiagram
                v-if="coneRows.length"
                :title="tr('result.coneTitle')"
                :rows="coneRows"
                :beam-label="tr('result.coneBeam')"
                :acceptance-label="tr('result.coneAcceptance')"
                :vertex-label="tr('result.coneVertex')"
                :status-labels="{
                    underfilled: tr('result.coneUnderfilled'),
                    matched: tr('result.coneMatched'),
                    overfilled: tr('result.coneOverfilled'),
                }"
                :col-axis="tr('result.coneAxis')"
                :col-beam="tr('result.coneColBeam')"
                :col-acceptance="tr('result.coneColAcceptance')"
                :col-match="tr('result.coneColMatch')"
            />
        </div>

        <div v-if="summaryRows.length" class="table-scroll">
            <table class="wide-table">
                <thead>
                    <tr>
                        <th scope="col">{{ tr('sweep.colMetric') }}</th>
                        <th scope="col">
                            {{ formatSpectral(currentWavelengthNm, spectralUnit) }}
                        </th>
                        <th scope="col">{{ tr('sweep.colBandRange') }}</th>
                    </tr>
                </thead>
                <tbody>
                    <tr v-for="row in summaryRows" :key="row.label">
                        <th scope="row">{{ row.label }}</th>
                        <td>{{ row.current }}</td>
                        <td>{{ row.band }}</td>
                    </tr>
                </tbody>
            </table>
        </div>
    </div>
</template>

<style scoped>
.sweep-panel {
    display: flex;
    flex-direction: column;
    gap: 16px;
}
.sweep-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
}
.sweep-scrubber {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12px;
    color: var(--muted);
    flex: 1 1 260px;
}
.sweep-scrubber input[type='range'] {
    flex: 1 1 140px;
    accent-color: var(--accent);
}
.sweep-scrubber output {
    min-width: 96px;
    text-align: right;
    color: var(--text);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
}
.sweep-metric {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--muted);
}
.sweep-viz-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(380px, 1fr));
    gap: 16px;
    align-items: start;
}
</style>
