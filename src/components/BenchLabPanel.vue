<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { watchDebounced } from '@vueuse/core';
import {
    Activity,
    AlertTriangle,
    CheckCircle2,
    Compass,
    PackagePlus,
    RefreshCw,
    ShieldAlert,
} from 'lucide-vue-next';
import { callTool, errorMessage } from '../api';
import { tr } from '../i18n';
import { formatSpectral, nmToSpectral, spectralToNm, spectralUnitLabel } from '../spectral';
import { usePreferencesStore } from '../stores/preferences';
import BandSweepPanel from './BandSweepPanel.vue';
import ConeMatchDiagram, { type ConeRow } from './ConeMatchDiagram.vue';
import VerdictBanner, { type VerdictTone } from './VerdictBanner.vue';
import SpotOverlayDiagram, { type SpotEllipse } from './SpotOverlayDiagram.vue';
import type {
    Bench,
    BenchAlignmentGuide,
    BenchCatalogItem,
    BenchLabCheck,
    BenchPathBreak,
    BenchReadoutReading,
    BenchStage,
    BenchValueBasis,
    BenchWavelengthSweep,
    Vec3,
} from '../bench';

interface StageControl {
    dof: 'position' | 'pzt';
    value: number;
    allowed: [number, number];
}

const props = defineProps<{
    bench: Bench;
    online: boolean;
    saving: boolean;
    labCheck: BenchLabCheck | null;
    labPending: boolean;
    labStale: boolean;
    labError: string;
}>();

const emit = defineEmits<{
    select: [id: string];
    addFromCatalog: [item: BenchCatalogItem];
    addBeamDump: [position: Vec3, direction: Vec3, branch: string];
    refreshLab: [];
    setStage: [id: string, dof: StageControl['dof'], value: number];
    scrubSegments: [payload: { active: [Vec3, Vec3][]; reference: [Vec3, Vec3][] } | null];
}>();

const stageError = ref<{ id: string; dof: StageControl['dof']; message: string }>();
watch(
    () => props.bench,
    () => (stageError.value = undefined),
);

function stageControls(stage: BenchStage): StageControl[] {
    const controls: StageControl[] = [
        { dof: 'position', value: stage.position_mm, allowed: stage.travel },
    ];
    if (stage.pzt) {
        controls.push({ dof: 'pzt', value: stage.pzt.value_um, allowed: stage.pzt.range_um });
    }
    return controls;
}

function editStage(stage: BenchStage, control: StageControl, event: Event): void {
    const input = event.target as HTMLInputElement;
    const value = input.valueAsNumber;
    const [min, max] = control.allowed;
    if (!Number.isFinite(value) || value < min || value > max) {
        stageError.value = {
            id: stage.id,
            dof: control.dof,
            message: tr('benchLab.stageRangeError', {
                stage: stage.id,
                control: tr(`benchLab.stageControls.${control.dof}`),
                value: input.value || '—',
                min,
                max,
            }),
        };
        input.value = String(control.value);
        return;
    }
    stageError.value = undefined;
    emit('setStage', stage.id, control.dof, value);
}

const preferences = usePreferencesStore();
const spectralUnit = computed(() => preferences.preferences.display.spectralUnit);
const labVerdict = computed<{ tone: VerdictTone; summary: string } | null>(() => {
    const lc = props.labCheck;
    if (!lc) return null;
    const minC = lc.gaussian.hits.length
        ? Math.min(...lc.gaussian.hits.map((h) => h.clearance_ratio)).toFixed(2)
        : '—';
    if (!lc.passed || lc.counts.errors > 0) {
        return {
            tone: 'bad',
            summary: tr('benchLab.verdictFail', {
                score: lc.readiness_score,
                errors: lc.counts.errors,
                warnings: lc.counts.warnings,
                minClearance: minC,
            }),
        };
    }
    if (lc.counts.warnings > 0) {
        return {
            tone: 'warn',
            summary: tr('benchLab.verdictWarn', {
                score: lc.readiness_score,
                warnings: lc.counts.warnings,
                minClearance: minC,
            }),
        };
    }
    return {
        tone: 'ok',
        summary: tr('benchLab.verdictPass', {
            score: lc.readiness_score,
            minClearance: minC,
        }),
    };
});

const inspectedElement = ref<string>('');
const SPOT_COLORS = ['var(--accent)', 'var(--warning)', 'var(--positive)', 'var(--danger)'];
const inspectedSurfaceSpots = computed<{ elementId: string; spots: SpotEllipse[] } | null>(() => {
    const lc = props.labCheck;
    if (!lc || !lc.gaussian.hits.length) return null;
    const defaultId =
        lc.gaussian.overlaps?.[0]?.element_id ??
        lc.gaussian.hits[lc.gaussian.hits.length - 1]!.element_id;
    const elementId =
        inspectedElement.value &&
        lc.gaussian.hits.some((h) => h.element_id === inspectedElement.value)
            ? inspectedElement.value
            : defaultId;
    const matching = lc.gaussian.hits.filter((h) => h.element_id === elementId);
    if (!matching.length) return null;
    const spots: SpotEllipse[] = matching.map((h, i) => {
        const [rx, ry] = h.footprint_radii_mm ?? [h.beam_radius_mm, h.beam_radius_mm];
        const [cx, cy] = h.local_hit_mm ?? [0, 0];
        return {
            label: h.source ? `${h.source} · ${h.branch}` : h.branch,
            color: SPOT_COLORS[i % SPOT_COLORS.length]!,
            rx,
            ry,
            cx,
            cy,
            fillOpacity: 0.1,
        };
    });
    return { elementId, spots };
});
function inspectHit(elementId: string): void {
    inspectedElement.value = elementId;
    emit('select', elementId);
}
const selectedCouplingIdx = ref(0);
const activeCoupling = computed(() => {
    const list = props.labCheck?.gaussian.couplings ?? [];
    if (!list.length) return null;
    return list[Math.min(selectedCouplingIdx.value, list.length - 1)] ?? null;
});
const activeCouplingSpots = computed<SpotEllipse[]>(() => {
    const c = activeCoupling.value;
    if (!c) return [];
    return [
        {
            label: `${c.source} · ${c.branch}`,
            color: 'var(--accent)',
            rx: c.spot_diameters_mm[0] / 2,
            ry: c.spot_diameters_mm[1] / 2,
            cx: c.center_offset_mm[0],
            cy: c.center_offset_mm[1],
            fillOpacity: 0.14,
        },
    ];
});
const activeCouplingCones = computed<ConeRow[]>(() => {
    const c = activeCoupling.value;
    if (!c || c.acceptance_f_number == null || !c.cone_status) return [];
    const af = c.acceptance_f_number;
    const labels = [tr('benchLab.inPlaneAxis'), tr('benchLab.outPlaneAxis')];
    const rows: ConeRow[] = [];
    for (let i = 0; i < 2; i++) {
        const bf = c.beam_f_numbers[i];
        const st = c.cone_status[i];
        if (bf != null && st) {
            rows.push({
                axisLabel: labels[i]!,
                beamFNumber: bf,
                acceptanceFNumber: af,
                status: st,
            });
        }
    }
    return rows;
});

const subtab = ref<'audit' | 'sweep' | 'alignment' | 'catalog'>('audit');
const sweepSourceId = ref('');
const sweepTargetId = ref('');
const sweepMinNm = ref(486.1327);
const sweepMaxNm = ref(656.2725);
const sweepSamples = ref(61);
const sweepResult = ref<BenchWavelengthSweep | null>(null);
const sweepPending = ref(false);
const sweepError = ref('');

function syncSweepDefaults(): void {
    const src =
        props.bench.sources.find((s) => s.id === sweepSourceId.value) ?? props.bench.sources[0];
    if (!src) return;
    if (sweepSourceId.value !== src.id) {
        sweepSourceId.value = src.id;
        if (src.sweep_band_nm) {
            sweepMinNm.value = src.sweep_band_nm[0];
            sweepMaxNm.value = src.sweep_band_nm[1];
        } else {
            sweepMinNm.value = Math.max(100, Number((src.wavelength * 0.9).toFixed(2)));
            sweepMaxNm.value = Math.min(20000, Number((src.wavelength * 1.1).toFixed(2)));
        }
    }
}
watch(() => props.bench.sources, syncSweepDefaults, { immediate: true, deep: true });
watch(sweepSourceId, () => {
    const src = props.bench.sources.find((s) => s.id === sweepSourceId.value);
    if (!src) return;
    if (src.sweep_band_nm) {
        sweepMinNm.value = src.sweep_band_nm[0];
        sweepMaxNm.value = src.sweep_band_nm[1];
    } else {
        sweepMinNm.value = Math.max(100, Number((src.wavelength * 0.9).toFixed(2)));
        sweepMaxNm.value = Math.min(20000, Number((src.wavelength * 1.1).toFixed(2)));
    }
});
function sweepDisplay(nm: number): number {
    const v = nmToSpectral(nm, spectralUnit.value);
    return Number.isFinite(v) ? Number(v.toPrecision(7)) : nm;
}
function onSweepBound(which: 'min' | 'max', event: Event): void {
    const raw = (event.target as HTMLInputElement).valueAsNumber;
    const nm = spectralToNm(raw, spectralUnit.value);
    if (!Number.isFinite(nm) || nm < 100 || nm > 20000) return;
    if (which === 'min') sweepMinNm.value = Number(nm.toPrecision(10));
    else sweepMaxNm.value = Number(nm.toPrecision(10));
}
async function runBenchSweep(): Promise<void> {
    if (!props.online || !sweepSourceId.value) return;
    const lo = Math.min(sweepMinNm.value, sweepMaxNm.value);
    const hi = Math.max(sweepMinNm.value, sweepMaxNm.value);
    if (!(hi > lo)) {
        sweepError.value = tr('analysis.needsTwoWavelengths');
        return;
    }
    sweepPending.value = true;
    sweepError.value = '';
    try {
        sweepResult.value = await callTool('bench_wavelength_sweep', {
            source_id: sweepSourceId.value,
            wavelength_min_nm: lo,
            wavelength_max_nm: hi,
            samples: sweepSamples.value,
            ...(sweepTargetId.value ? { target_element_id: sweepTargetId.value } : {}),
            bench: props.bench,
        });
    } catch (e) {
        sweepError.value = errorMessage(e);
        sweepResult.value = null;
    } finally {
        sweepPending.value = false;
    }
}
watch(subtab, (t) => {
    if (t !== 'sweep') emit('scrubSegments', null);
    else if (!sweepResult.value) void runBenchSweep();
});
const guide = ref<BenchAlignmentGuide | null>(null);
const guidePending = ref(false);
const guideError = ref('');

const catalogItems = ref<BenchCatalogItem[]>([]);
const catalogQuery = ref('');
const catalogKind = ref('');
const catalogError = ref('');

/** Latest alignment request; an older reply arriving late is dropped. */
let alignmentRequest = 0;
async function loadAlignment(): Promise<void> {
    if (!props.online) return;
    const request = ++alignmentRequest;
    guidePending.value = true;
    guideError.value = '';
    try {
        const result = await callTool('bench_alignment_guide', { bench: props.bench });
        if (request === alignmentRequest) guide.value = result;
    } catch (e) {
        if (request === alignmentRequest) guideError.value = errorMessage(e);
    } finally {
        if (request === alignmentRequest) guidePending.value = false;
    }
}

async function loadCatalog(): Promise<void> {
    if (!props.online) return;
    catalogError.value = '';
    try {
        const res = await callTool('bench_catalog', {
            ...(catalogQuery.value.trim() ? { query: catalogQuery.value.trim() } : {}),
            ...(catalogKind.value ? { kind: catalogKind.value } : {}),
        });
        catalogItems.value = res.items;
    } catch (e) {
        catalogError.value = errorMessage(e);
    }
}

watch(subtab, (t) => {
    if (t === 'alignment') void loadAlignment();
    if (t === 'catalog' && catalogItems.value.length === 0) void loadCatalog();
});

// A drag edits the bench on every pointer move; ask for the guide once it rests.
watchDebounced(
    () => props.bench,
    () => {
        if (subtab.value === 'alignment') void loadAlignment();
    },
    { deep: true, debounce: 250 },
);

onMounted(() => {
    void loadCatalog();
});

// Modal camera readouts follow the lab check: one revisioned request per
// detector that declares a readout, refreshed whenever the check reruns. Each
// result keeps the bench snapshot it was computed from and is shown only while
// that snapshot is current and its revision matches a fresh lab check.
const readoutResults = ref<{ snapshot: string; readings: BenchReadoutReading[] }>();
const readoutError = ref('');
let readoutRequest = 0;
let requestSnapshot = '';
const benchSnapshot = computed(() => JSON.stringify(props.bench));
const readouts = computed(() => {
    const result = readoutResults.value;
    if (!result || result.snapshot !== benchSnapshot.value || props.labStale) return [];
    return result.readings.filter((r) => r.revision === props.labCheck?.revision);
});
async function loadReadouts(): Promise<void> {
    const detectors = props.bench.elements
        .filter((e) => e.kind === 'detector' && e.readout)
        .map((e) => e.id);
    const request = ++readoutRequest;
    const snapshot = benchSnapshot.value;
    requestSnapshot = snapshot;
    const bench = JSON.parse(snapshot) as Bench;
    readoutResults.value = undefined;
    readoutError.value = '';
    if (!props.online || detectors.length === 0) return;
    try {
        const readings = await Promise.all(
            detectors.map((detector) => callTool('bench_readout', { bench, detector })),
        );
        if (request !== readoutRequest || snapshot !== benchSnapshot.value) return;
        readoutResults.value = { snapshot, readings };
    } catch (e) {
        if (request !== readoutRequest || snapshot !== benchSnapshot.value) return;
        readoutError.value = errorMessage(e);
    }
}
watch(
    () => props.labCheck,
    () => void loadReadouts(),
    { immediate: true },
);
watch(benchSnapshot, (snapshot) => {
    // An edit invalidates the shown readings at once; the next lab check reloads
    // them. A request already started for this very snapshot is kept.
    if (snapshot === requestSnapshot) return;
    readoutRequest++;
    readoutResults.value = undefined;
    readoutError.value = '';
});
const peak = (r: BenchReadoutReading) =>
    Math.max(1e-300, ...r.ports.flatMap((p) => p.modes.map((m) => m.intensity)));
const cellShade = (r: BenchReadoutReading, value: number) =>
    `color-mix(in srgb, var(--accent, #0d9488) ${Math.round((100 * value) / peak(r))}%, transparent)`;
const modalValue = (n: number) =>
    Math.abs(n) < 1e-9 ? '0' : Math.abs(n) < 1e-3 ? n.toExponential(1) : n.toFixed(3);

const scoreClass = computed(() => {
    const score = props.labCheck?.readiness_score ?? 0;
    if (score >= 85) return 'badge-ok';
    if (score >= 60) return 'badge-warn';
    return 'badge-bad';
});

const fmt = (n: number | null | undefined, digits = 2) =>
    n === null || n === undefined ? '—' : n.toFixed(digits);
const reading = (n: number) => Number(n.toPrecision(10)).toString();
const interruption = ({ element, port, reason }: BenchPathBreak) =>
    `${element} / ${port} (${reason})`;
/** The value's basis, its assumptions and omissions, in one line. */
const basisText = (basis: BenchValueBasis) =>
    [
        tr(`benchLab.readings.basisKind.${basis.kind}`),
        ...(basis.assumptions ?? []).map((a) =>
            tr(`benchLab.readings.assumption.${a.code}`, {
                elements: (a.elements ?? []).join(', '),
            }).trim(),
        ),
        ...(basis.omitted ?? []).map((o) => tr(`benchLab.readings.omission.${o.code}`)),
    ].join(' · ');
const statusBadge = {
    pass: 'badge-ok',
    indeterminate: 'badge-warn',
    fail: 'badge-bad',
    unreachable: 'badge-bad',
} as const;
</script>

<template>
    <section class="panel lab-panel" aria-label="Lab engineering assistant">
        <fieldset
            v-for="stage in bench.stages"
            :key="stage.id"
            class="stage-controls"
            :disabled="!online || saving"
        >
            <legend>{{ tr('benchLab.stageTitle', { stage: stage.id }) }}</legend>
            <small class="note">{{ stage.members.join(', ') }}</small>
            <div v-for="control in stageControls(stage)" :key="control.dof" class="stage-control">
                <label>
                    {{ tr(`benchLab.stageControls.${control.dof}`) }}
                    <input
                        type="number"
                        step="any"
                        :min="control.allowed[0]"
                        :max="control.allowed[1]"
                        :value="control.value"
                        @change="editStage(stage, control, $event)"
                    />
                </label>
                <input
                    type="range"
                    step="any"
                    :aria-label="tr(`benchLab.stageControls.${control.dof}`)"
                    :min="control.allowed[0]"
                    :max="control.allowed[1]"
                    :value="control.value"
                    @input="editStage(stage, control, $event)"
                />
                <small class="note">{{ control.allowed.join(' … ') }}</small>
                <p
                    v-if="stageError?.id === stage.id && stageError.dof === control.dof"
                    class="json-error"
                    role="alert"
                >
                    {{ stageError.message }}
                </p>
            </div>
        </fieldset>
        <div class="lab-tabs" role="tablist">
            <button
                type="button"
                role="tab"
                :aria-selected="subtab === 'audit'"
                @click="subtab = 'audit'"
            >
                <ShieldAlert :size="14" /> {{ tr('benchLab.tabAudit') }}
                <span v-if="labCheck && !labStale" class="badge" :class="scoreClass">
                    {{ labCheck.readiness_score }}/100
                </span>
            </button>
            <button
                type="button"
                role="tab"
                :aria-selected="subtab === 'sweep'"
                @click="subtab = 'sweep'"
            >
                <Activity :size="14" /> {{ tr('sweep.tabSweep') }}
            </button>
            <button
                type="button"
                role="tab"
                :aria-selected="subtab === 'alignment'"
                @click="subtab = 'alignment'"
            >
                <Compass :size="14" /> {{ tr('benchLab.tabAlignment') }}
            </button>
            <button
                type="button"
                role="tab"
                :aria-selected="subtab === 'catalog'"
                @click="subtab = 'catalog'"
            >
                <PackagePlus :size="14" /> {{ tr('benchLab.tabCatalog') }}
            </button>
            <div class="spacer"></div>
            <button
                v-if="subtab === 'audit'"
                type="button"
                class="small"
                :disabled="!online || labPending"
                @click="emit('refreshLab')"
            >
                <RefreshCw :size="12" /> {{ tr('benchLab.refresh') }}
            </button>
            <button
                v-if="subtab === 'alignment'"
                type="button"
                class="small"
                :disabled="!online || guidePending"
                @click="loadAlignment"
            >
                <RefreshCw :size="12" /> {{ tr('benchLab.refresh') }}
            </button>
        </div>

        <!-- TAB 1: LAB READINESS & CLEARANCE AUDIT -->
        <div v-if="subtab === 'audit'" class="lab-body">
            <p v-if="labError" class="json-error" role="alert">{{ labError }}</p>
            <p v-if="labPending && !labCheck" class="note">{{ tr('benchLab.checking') }}</p>
            <template v-else-if="labCheck">
                <p class="lab-revision" role="status">
                    <span v-if="labStale" class="badge badge-warn" data-lab-stale>{{
                        tr('benchLab.readings.stale')
                    }}</span>
                    {{ tr('benchLab.readings.revision', { revision: labCheck.revision }) }}
                    ·
                    {{ tr(labCheck.saved ? 'benchLab.readings.saved' : 'benchLab.readings.draft') }}
                    <span v-if="labPending && labStale" class="note">{{
                        tr('benchLab.checking')
                    }}</span>
                </p>

                <VerdictBanner
                    v-if="labVerdict && !labStale"
                    :tone="labVerdict.tone"
                    :summary="labVerdict.summary"
                />

                <p v-if="readoutError" class="json-error" role="alert">{{ readoutError }}</p>
                <div
                    v-for="r in readouts"
                    :key="`readout:${r.detector}`"
                    class="lab-section"
                    :data-modal-readout="r.detector"
                >
                    <h4>
                        {{
                            tr('benchLab.readings.modal', {
                                detector: r.detector,
                                normalization: tr(
                                    `benchLab.readings.normalization.${r.normalization}`,
                                ),
                            })
                        }}
                        <span class="note">{{
                            tr('benchLab.readings.revision', { revision: r.revision })
                        }}</span>
                    </h4>
                    <small v-if="r.phase_basis" class="assertion-detail" data-basis>{{
                        tr('benchLab.readings.basis', { basis: basisText(r.phase_basis) })
                    }}</small>
                    <table class="modal-heatmap">
                        <thead>
                            <tr>
                                <th></th>
                                <th v-for="m in r.ports[0]?.modes ?? []" :key="m.index">
                                    {{ m.index }}
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            <tr v-for="port in r.ports" :key="port.id">
                                <th :title="port.arms.join(', ')">{{ port.id }}</th>
                                <td
                                    v-for="m in port.modes"
                                    :key="m.index"
                                    :data-port="port.id"
                                    :data-mode="m.index"
                                    :style="{ backgroundColor: cellShade(r, m.intensity) }"
                                    :title="
                                        tr('benchLab.readings.fraction', {
                                            value: fmt(100 * m.fraction, 1),
                                        })
                                    "
                                >
                                    {{ modalValue(m.intensity) }}
                                </td>
                            </tr>
                        </tbody>
                    </table>
                    <ul v-if="r.signals.length" class="lab-readings">
                        <li
                            v-for="signal in r.signals"
                            :key="signal.pair"
                            :data-signal="signal.pair"
                        >
                            <b>{{ signal.pair }}</b>
                            <span>{{
                                tr('benchLab.readings.quadratures', {
                                    real: modalValue(signal.real),
                                    imag: modalValue(signal.imag),
                                })
                            }}</span>
                        </li>
                    </ul>
                    <p v-for="w in r.warnings" :key="w" class="note">{{ w }}</p>
                </div>

                <div v-if="labCheck.stages.length || labCheck.branches.length" class="lab-section">
                    <h4>{{ tr('benchLab.readings.paths') }}</h4>
                    <ul class="lab-readings">
                        <li
                            v-for="stage in labCheck.stages"
                            :key="`stage:${stage.id}`"
                            :data-stage-reading="stage.id"
                        >
                            <b>{{ tr('benchLab.stageTitle', { stage: stage.id }) }}</b>
                            <span>{{
                                tr('benchLab.readings.position', {
                                    value: reading(stage.position_mm),
                                })
                            }}</span>
                            <span v-if="stage.pzt_um !== null"
                                >PZT {{ reading(stage.pzt_um) }} µm</span
                            >
                        </li>
                        <li
                            v-for="arm in labCheck.branches"
                            :key="`branch:${arm.id}`"
                            :data-branch-reading="arm.id"
                        >
                            <b>
                                <span
                                    class="arm-swatch"
                                    :style="{ backgroundColor: arm.color }"
                                ></span>
                                {{ arm.id }}
                            </b>
                            <span v-for="stage in arm.stage_ids" :key="stage" class="note">
                                {{ tr('benchLab.stageTitle', { stage }) }}
                            </span>
                            <span v-if="arm.break" class="note">
                                {{ tr('benchLab.readings.unavailable') }} ·
                                {{ interruption(arm.break) }}
                            </span>
                            <span v-for="(path, index) in arm.paths" :key="index">
                                <span v-if="arm.paths.length > 1" class="note"
                                    >{{ path.source }} ·
                                    {{ formatSpectral(path.wavelength_nm, spectralUnit) }} ·
                                </span>
                                {{
                                    tr(
                                        path.break
                                            ? 'benchLab.readings.partialOpl'
                                            : 'benchLab.readings.opl',
                                        { value: reading(path.opl_mm) },
                                    )
                                }}
                                <span v-if="path.break" class="note">
                                    · {{ interruption(path.break) }}</span
                                >
                            </span>
                        </li>
                    </ul>
                </div>

                <div v-if="labCheck.assertions.length" class="lab-section">
                    <h4>{{ tr('benchLab.readings.assertions') }}</h4>
                    <ul class="lab-readings">
                        <li
                            v-for="result in labCheck.assertions"
                            :key="result.assertion"
                            :data-assertion="result.assertion"
                            :data-status="result.status"
                            :class="{
                                'failed-assertion':
                                    result.status === 'fail' || result.status === 'unreachable',
                                'undecided-assertion': result.status === 'indeterminate',
                            }"
                        >
                            <b>{{ result.assertion }}</b>
                            <span class="note">{{
                                tr(`benchLab.readings.kind.${result.kind}`)
                            }}</span>
                            <span class="badge" :class="statusBadge[result.status]">
                                {{ tr(`benchLab.readings.status.${result.status}`) }}
                            </span>
                            <span class="note">{{ result.branches.join(' / ') }}</span>
                            <span v-if="typeof result.value === 'number'">
                                {{ result.kind === 'image_rotation' ? 'θ' : 'ΔOPL' }}
                                {{ reading(result.value) }}
                                {{ result.unit === 'um' ? 'µm' : result.unit }}
                            </span>
                            <span v-else-if="result.value && 'difference' in result.value">
                                Δ {{ reading(result.value.difference) }} {{ result.unit }} @
                                {{ formatSpectral(result.value.wavelength_nm, spectralUnit) }}
                            </span>
                            <span v-else-if="result.value && 'parity' in result.value">
                                {{ result.value.reflections.join(' / ') }} ·
                                {{ result.value.parity }}
                            </span>
                            <span v-else-if="result.value">
                                Δr {{ reading(result.value.position_mm) }} mm · Δθ
                                {{ reading(result.value.angle_mrad) }} mrad
                            </span>
                            <small class="assertion-detail">
                                <template v-if="result.residual !== null">
                                    {{
                                        tr('benchLab.readings.residual', {
                                            value: reading(result.residual),
                                            unit: result.unit === 'um' ? 'µm' : result.unit,
                                        })
                                    }}
                                    ·
                                </template>
                                {{
                                    tr('benchLab.readings.limit', {
                                        target: reading(result.target),
                                        tolerance: reading(result.tolerance),
                                        unit: result.unit === 'um' ? 'µm' : result.unit,
                                    })
                                }}
                            </small>
                            <small
                                v-if="result.basis && result.status !== 'unreachable'"
                                class="assertion-detail"
                                data-basis
                                :title="result.basis.omitted?.map((o) => o.detail).join('\n')"
                                >{{
                                    tr('benchLab.readings.basis', {
                                        basis: basisText(result.basis),
                                    })
                                }}</small
                            >
                            <span v-if="result.break" class="assertion-detail">
                                {{
                                    tr('benchLab.readings.interrupted', {
                                        location: interruption(result.break),
                                    })
                                }}
                            </span>
                            <small v-else class="assertion-detail note"
                                >{{ result.at.element }} / {{ result.at.port }}</small
                            >
                        </li>
                    </ul>
                </div>

                <div
                    v-if="labCheck.handedness?.length || labCheck.relays?.length"
                    class="lab-section"
                >
                    <h4>{{ tr('benchLab.readings.optics') }}</h4>
                    <ul class="lab-readings">
                        <li
                            v-for="hand in labCheck.handedness ?? []"
                            :key="`hand:${hand.branch}`"
                            :data-handedness-reading="hand.branch"
                        >
                            {{
                                tr('benchLab.readings.handedness', {
                                    branch: hand.branch,
                                    count: hand.reflections,
                                    hand: tr(
                                        hand.handedness < 0
                                            ? 'benchLab.readings.mirrored'
                                            : 'benchLab.readings.upright',
                                    ),
                                })
                            }}
                        </li>
                        <li
                            v-for="relay in labCheck.relays ?? []"
                            :key="`relay:${relay.id}`"
                            :data-relay-reading="relay.id"
                            :class="{ 'failed-assertion': relay.checks.some((c) => !c.passed) }"
                        >
                            <b>{{
                                tr('benchLab.readings.relay', {
                                    id: relay.id,
                                    branch: relay.branch,
                                })
                            }}</b>
                            <span v-if="relay.abcd"
                                >A {{ reading(relay.abcd[0]) }} · B {{ reading(relay.abcd[1]) }} mm
                                · C {{ reading(relay.abcd[2]) }} /mm · D
                                {{ reading(relay.abcd[3]) }}</span
                            >
                            <span v-if="relay.pupil_image_mm !== null" class="note">{{
                                tr('benchLab.readings.pupilImage', {
                                    stop: relay.pupil_stop ?? '',
                                    target: relay.pupil_target ?? '',
                                    value: reading(relay.pupil_image_mm),
                                })
                            }}</span>
                            <span
                                v-for="check in relay.checks"
                                :key="check.kind"
                                :class="['badge', check.passed ? 'badge-ok' : 'badge-bad']"
                                >{{ check.kind }}
                                <template v-if="check.value !== null">{{
                                    reading(check.value)
                                }}</template></span
                            >
                            <span
                                v-for="check in relay.checks.filter((c) => c.deviations_mm)"
                                :key="`dev:${check.kind}`"
                                class="note"
                                >{{
                                    tr('benchLab.readings.deviations', {
                                        values: (check.deviations_mm ?? [])
                                            .map((v) => reading(v))
                                            .join(' / '),
                                    })
                                }}</span
                            >
                            <span
                                v-if="relay.checks.find((c) => c.basis)?.basis"
                                class="note"
                                data-basis
                                >{{
                                    tr('benchLab.readings.basis', {
                                        basis: basisText(relay.checks.find((c) => c.basis)!.basis!),
                                    })
                                }}</span
                            >
                            <span v-if="relay.break" class="note">{{
                                interruption(relay.break)
                            }}</span>
                        </li>
                    </ul>
                </div>

                <div
                    v-if="
                        labCheck.periscopes?.length ||
                        labCheck.folds?.length ||
                        labCheck.zones?.length
                    "
                    class="lab-section"
                >
                    <h4>{{ tr('benchLab.readings.layout') }}</h4>
                    <ul class="lab-readings">
                        <li
                            v-for="periscope in labCheck.periscopes ?? []"
                            :key="`periscope:${periscope.id}`"
                            :data-periscope-reading="periscope.id"
                            :class="{ 'failed-assertion': periscope.conflicts.length > 0 }"
                        >
                            <b>{{ tr('benchLab.readings.periscope', { id: periscope.id }) }}</b>
                            <span v-if="periscope.exit_height_mm !== null">{{
                                tr('benchLab.readings.exitHeight', {
                                    value: reading(periscope.exit_height_mm),
                                })
                            }}</span>
                            <span v-if="periscope.min_clearance_mm !== null">{{
                                tr('benchLab.readings.clearance', {
                                    value: reading(periscope.min_clearance_mm),
                                    element: periscope.nearest_element ?? '',
                                })
                            }}</span>
                            <span v-if="periscope.conflicts.length" class="badge badge-bad">{{
                                tr('benchLab.readings.conflicts', {
                                    elements: periscope.conflicts.join(', '),
                                })
                            }}</span>
                            <span v-if="periscope.break" class="note">{{
                                interruption(periscope.break)
                            }}</span>
                        </li>
                        <li
                            v-for="fold in labCheck.folds ?? []"
                            :key="`fold:${fold.id}`"
                            :data-fold-reading="fold.id"
                        >
                            <b>{{ tr('benchLab.readings.fold', { id: fold.id }) }}</b>
                            <span v-if="fold.break" class="note">
                                {{ tr('benchLab.readings.unavailable') }} ·
                                {{ interruption(fold.break) }}
                            </span>
                            <span v-for="(path, index) in fold.paths" :key="index">
                                <span v-if="fold.paths.length > 1" class="note"
                                    >{{ path.source }} ·
                                    {{ formatSpectral(path.wavelength_nm, spectralUnit) }} ·
                                </span>
                                {{
                                    tr('benchLab.readings.length', {
                                        value: reading(path.length_mm),
                                    })
                                }}
                                <span v-if="path.break" class="note">
                                    · {{ interruption(path.break) }}</span
                                >
                            </span>
                        </li>
                        <li
                            v-for="zone in labCheck.zones ?? []"
                            :key="`zone:${zone.id}`"
                            :data-zone-reading="zone.id"
                            :class="{ 'failed-assertion': zone.out_of_bounds.length > 0 }"
                        >
                            <b>{{ zone.label || zone.id }}</b>
                            <span>{{
                                tr('benchLab.readings.zoneArea', {
                                    value: reading(zone.area_mm2 / 100),
                                    count: zone.members.length,
                                })
                            }}</span>
                            <span v-if="zone.out_of_bounds.length" class="badge badge-bad">{{
                                tr('benchLab.readings.outOfZone', {
                                    elements: zone.out_of_bounds.join(', '),
                                })
                            }}</span>
                        </li>
                    </ul>
                </div>

                <dl class="metrics">
                    <div>
                        <dt>{{ tr('benchLab.readiness') }}</dt>
                        <dd>
                            {{ labCheck.readiness_score }}
                            <small>/ 100</small>
                        </dd>
                    </div>
                    <div>
                        <dt>{{ tr('benchLab.errors') }}</dt>
                        <dd>{{ labCheck.counts.errors }}</dd>
                    </div>
                    <div>
                        <dt>{{ tr('benchLab.warnings') }}</dt>
                        <dd>{{ labCheck.counts.warnings }}</dd>
                    </div>
                    <div>
                        <dt>{{ tr('benchLab.beamDumps') }}</dt>
                        <dd>{{ labCheck.recommended_beam_dumps.length }}</dd>
                    </div>
                </dl>

                <div v-if="labCheck.issues.length" class="lab-section">
                    <h4>{{ tr('benchLab.issues') }} ({{ labCheck.issues.length }})</h4>
                    <ul class="issue-list">
                        <li
                            v-for="(issue, idx) in labCheck.issues"
                            :key="idx"
                            class="issue-row"
                            :class="`sev-${issue.severity}`"
                        >
                            <span
                                class="badge"
                                :class="
                                    issue.severity === 'error'
                                        ? 'badge-bad'
                                        : issue.severity === 'warning'
                                          ? 'badge-warn'
                                          : 'badge-info'
                                "
                            >
                                {{ issue.code }}
                            </span>
                            <button
                                v-if="issue.element_id"
                                type="button"
                                class="small"
                                @click="emit('select', issue.element_id)"
                            >
                                {{ issue.element_id }}
                            </button>
                            <div class="issue-text">
                                <span>{{ issue.message }}</span>
                                <small v-if="issue.branch" class="note">
                                    {{ issue.branch }}
                                </small>
                            </div>
                        </li>
                    </ul>
                </div>
                <p v-else class="note ok-inline">
                    <CheckCircle2 :size="14" /> {{ tr('benchLab.allClear') }}
                </p>

                <div v-if="labCheck.recommended_beam_dumps.length" class="lab-section">
                    <h4><AlertTriangle :size="13" /> {{ tr('benchLab.beamDumpSection') }}</h4>
                    <div class="table-scroll">
                        <table>
                            <thead>
                                <tr>
                                    <th>{{ tr('bench.branch') }}</th>
                                    <th>{{ tr('benchLab.recommendedPos') }}</th>
                                    <th>{{ tr('bench.sourcePower') }}</th>
                                    <th></th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr v-for="(bd, i) in labCheck.recommended_beam_dumps" :key="i">
                                    <td>{{ bd.branch }}</td>
                                    <td>
                                        {{ bd.position.map((v) => v.toFixed(1)).join(', ') }} mm
                                    </td>
                                    <td>{{ bd.power.toFixed(3) }}</td>
                                    <td>
                                        <button
                                            type="button"
                                            class="small primary"
                                            :disabled="labStale"
                                            @click="
                                                emit(
                                                    'addBeamDump',
                                                    bd.position,
                                                    bd.direction,
                                                    bd.branch,
                                                )
                                            "
                                        >
                                            + {{ tr('benchLab.placeDump') }}
                                        </button>
                                    </td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                </div>

                <div class="eng-two-col">
                    <div v-if="labCheck.gaussian.hits.length" class="lab-section">
                        <h4>{{ tr('benchLab.gaussianClearance') }}</h4>
                        <div class="table-scroll">
                            <table>
                                <thead>
                                    <tr>
                                        <th>ID</th>
                                        <th>{{ tr('benchLab.footprintCol') }}</th>
                                        <th>{{ tr('benchLab.incidenceCol') }}</th>
                                        <th>R_ap / ω</th>
                                        <th>{{ tr('opt.status') }}</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    <tr
                                        v-for="(h, i) in labCheck.gaussian.hits"
                                        :key="i"
                                        @click="inspectHit(h.element_id)"
                                    >
                                        <td>
                                            <b>{{ h.element_id }}</b>
                                        </td>
                                        <td>
                                            <template v-if="h.footprint_radii_mm">
                                                {{ fmt(h.footprint_radii_mm[0] * 2, 3) }} ×
                                                {{ fmt(h.footprint_radii_mm[1] * 2, 3) }}
                                            </template>
                                            <template v-else>
                                                {{ fmt(h.beam_diameter_mm, 3) }}
                                            </template>
                                        </td>
                                        <td>
                                            {{
                                                h.incidence_deg != null
                                                    ? `${fmt(h.incidence_deg, 1)}°`
                                                    : '—'
                                            }}
                                        </td>
                                        <td>{{ fmt(h.clearance_ratio, 2) }}×</td>
                                        <td>
                                            <span
                                                class="badge"
                                                :class="
                                                    h.status === 'ok'
                                                        ? 'badge-ok'
                                                        : h.status === 'tight'
                                                          ? 'badge-warn'
                                                          : 'badge-bad'
                                                "
                                            >
                                                {{ h.status }}
                                            </span>
                                        </td>
                                    </tr>
                                </tbody>
                            </table>
                        </div>
                    </div>

                    <div v-if="inspectedSurfaceSpots" class="lab-section">
                        <SpotOverlayDiagram
                            :title="`${tr('benchLab.surfaceFootprintTitle')} · ${inspectedSurfaceSpots.elementId}`"
                            :spots="inspectedSurfaceSpots.spots"
                            :x-axis-label="tr('benchLab.inPlaneAxis')"
                            :y-axis-label="tr('benchLab.outPlaneAxis')"
                        />
                    </div>
                </div>

                <div v-if="labCheck.gaussian.overlaps?.length" class="lab-section">
                    <h4>{{ tr('benchLab.surfaceOverlapTitle') }}</h4>
                    <div class="table-scroll">
                        <table>
                            <thead>
                                <tr>
                                    <th>ID</th>
                                    <th>{{ tr('benchLab.overlapBeams') }}</th>
                                    <th>{{ tr('benchLab.overlapRatio') }}</th>
                                    <th>{{ tr('benchLab.overlapSeparation') }}</th>
                                    <th>{{ tr('benchLab.overlapCoverage') }}</th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr
                                    v-for="(ov, oi) in labCheck.gaussian.overlaps"
                                    :key="oi"
                                    @click="inspectHit(ov.element_id)"
                                >
                                    <td>
                                        <b>{{ ov.element_id }}</b>
                                    </td>
                                    <td>
                                        {{ ov.sources[0] }}:{{ ov.branches[0] }} /
                                        {{ ov.sources[1] }}:{{ ov.branches[1] }}
                                    </td>
                                    <td>
                                        {{ fmt(ov.diameter_ratio[0], 2) }} ×
                                        {{ fmt(ov.diameter_ratio[1], 2) }}
                                    </td>
                                    <td>{{ fmt(ov.centroid_separation_mm, 3) }} mm</td>
                                    <td>
                                        <span v-if="ov.first_covers_second" class="badge badge-ok">
                                            {{
                                                tr('benchLab.overlapCovers', {
                                                    outer: ov.sources[0],
                                                    inner: ov.sources[1],
                                                })
                                            }}
                                        </span>
                                        <span
                                            v-else-if="ov.second_covers_first"
                                            class="badge badge-ok"
                                        >
                                            {{
                                                tr('benchLab.overlapCovers', {
                                                    outer: ov.sources[1],
                                                    inner: ov.sources[0],
                                                })
                                            }}
                                        </span>
                                        <span v-else class="badge badge-warn">
                                            {{ tr('benchLab.overlapPartial') }}
                                        </span>
                                    </td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                </div>

                <div v-if="labCheck.gaussian.couplings?.length" class="lab-section">
                    <h4>{{ tr('benchLab.couplingSection') }}</h4>
                    <div class="table-scroll">
                        <table>
                            <thead>
                                <tr>
                                    <th>ID</th>
                                    <th>{{ tr('benchLab.couplingSpot') }}</th>
                                    <th>{{ tr('benchLab.couplingOffset') }}</th>
                                    <th>{{ tr('benchLab.couplingThroughput') }}</th>
                                    <th>f/#</th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr
                                    v-for="(cp, ci) in labCheck.gaussian.couplings"
                                    :key="`${cp.element_id}:${cp.branch}:${cp.region_port ?? ci}`"
                                    @click="
                                        selectedCouplingIdx = ci;
                                        inspectHit(cp.element_id);
                                    "
                                >
                                    <td>
                                        <b>{{ cp.element_id }}</b>
                                        <small v-if="cp.region_port"> :{{ cp.region_port }}</small>
                                    </td>
                                    <td>
                                        {{ fmt(cp.spot_diameters_mm[0], 3) }} ×
                                        {{ fmt(cp.spot_diameters_mm[1], 3) }}
                                    </td>
                                    <td>
                                        {{ fmt(cp.center_offset_mm[0], 3) }},
                                        {{ fmt(cp.center_offset_mm[1], 3) }}
                                    </td>
                                    <td>
                                        {{
                                            cp.throughput != null
                                                ? `${fmt(cp.throughput * 100, 1)}%`
                                                : '—'
                                        }}
                                    </td>
                                    <td>
                                        <template v-if="cp.beam_f_numbers[0] != null">
                                            f/{{ fmt(cp.beam_f_numbers[0], 1) }}
                                            <template v-if="cp.beam_f_numbers[1] != null">
                                                × f/{{ fmt(cp.beam_f_numbers[1], 1) }}
                                            </template>
                                        </template>
                                        <template v-else>—</template>
                                    </td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                    <div v-if="activeCoupling" class="eng-two-col">
                        <SpotOverlayDiagram
                            v-if="activeCoupling.slit_size_mm"
                            :title="`${tr('benchLab.couplingSlitTitle')} · ${activeCoupling.element_id}`"
                            :spots="activeCouplingSpots"
                            :slit="{
                                width: activeCoupling.slit_size_mm[0],
                                height: activeCoupling.slit_size_mm[1],
                                label: tr('benchLab.couplingSlitLabel', {
                                    w: fmt(activeCoupling.slit_size_mm[0], 3),
                                    h: fmt(activeCoupling.slit_size_mm[1], 3),
                                }),
                            }"
                            :x-axis-label="tr('benchLab.inPlaneAxis')"
                            :y-axis-label="tr('benchLab.outPlaneAxis')"
                        />
                        <ConeMatchDiagram
                            v-if="activeCouplingCones.length"
                            :title="`${tr('result.coneTitle')} · ${activeCoupling.element_id}`"
                            :rows="activeCouplingCones"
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
                    <small v-if="activeCoupling?.basis" class="assertion-detail" data-basis>{{
                        tr('benchLab.readings.basis', { basis: basisText(activeCoupling.basis) })
                    }}</small>
                </div>

                <div class="eng-two-col">
                    <div v-if="labCheck.clamping.length" class="lab-section">
                        <h4>{{ tr('benchLab.clampingTable') }}</h4>
                        <div class="table-scroll">
                            <table>
                                <thead>
                                    <tr>
                                        <th>ID</th>
                                        <th>{{ tr('benchLab.hole') }}</th>
                                        <th>Δ (mm)</th>
                                        <th>{{ tr('benchLab.clampingStatus') }}</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    <tr
                                        v-for="c in labCheck.clamping"
                                        :key="c.element_id"
                                        @click="emit('select', c.element_id)"
                                    >
                                        <td>
                                            <b>{{ c.element_id }}</b>
                                        </td>
                                        <td>C{{ c.hole[0] }}, R{{ c.hole[1] }}</td>
                                        <td>{{ fmt(c.offset_mm, 1) }}</td>
                                        <td>
                                            <span
                                                class="badge"
                                                :class="
                                                    c.style === 'direct_hole'
                                                        ? 'badge-ok'
                                                        : c.style === 'clamping_fork'
                                                          ? 'badge-info'
                                                          : 'badge-bad'
                                                "
                                            >
                                                {{ c.style }}
                                            </span>
                                        </td>
                                    </tr>
                                </tbody>
                            </table>
                        </div>
                    </div>
                </div>
            </template>
        </div>

        <!-- TAB: BAND SWEEP -->
        <div v-else-if="subtab === 'sweep'" class="lab-body">
            <div class="sweep-controls">
                <label>
                    {{ tr('sweep.sourceLabel') }}
                    <select v-model="sweepSourceId">
                        <option v-for="s in bench.sources" :key="s.id" :value="s.id">
                            {{ s.id }}
                        </option>
                    </select>
                </label>
                <label>
                    {{ tr('sweep.bandMin') }} ({{ spectralUnitLabel(spectralUnit) }})
                    <input
                        type="number"
                        step="any"
                        :value="sweepDisplay(sweepMinNm)"
                        @change="onSweepBound('min', $event)"
                    />
                </label>
                <label>
                    {{ tr('sweep.bandMax') }} ({{ spectralUnitLabel(spectralUnit) }})
                    <input
                        type="number"
                        step="any"
                        :value="sweepDisplay(sweepMaxNm)"
                        @change="onSweepBound('max', $event)"
                    />
                </label>
                <label>
                    {{ tr('sweep.targetLabel') }}
                    <select v-model="sweepTargetId">
                        <option value="">Auto</option>
                        <option v-for="el in bench.elements" :key="el.id" :value="el.id">
                            {{ el.id }}
                        </option>
                    </select>
                </label>
                <label>
                    {{ tr('sweep.samples') }}
                    <input v-model.number="sweepSamples" type="number" min="2" max="241" step="1" />
                </label>
                <button
                    type="button"
                    class="small primary"
                    :disabled="!online || sweepPending"
                    @click="runBenchSweep"
                >
                    {{ tr('sweep.runSweep') }}
                </button>
            </div>
            <p v-if="sweepError" class="json-error" role="alert">{{ sweepError }}</p>
            <BandSweepPanel
                v-if="sweepResult"
                :bench-sweep="sweepResult"
                @scrub-segments="emit('scrubSegments', $event)"
            />
        </div>

        <!-- TAB 2: ALIGNMENT & BEAM-WALKING GUIDE -->
        <div v-else-if="subtab === 'alignment'" class="lab-body">
            <p v-if="guideError" role="alert" class="json-error">{{ guideError }}</p>
            <p v-else-if="guidePending && !guide" class="note">{{ tr('benchLab.loading') }}</p>
            <template v-else-if="guide">
                <div class="lab-section">
                    <h4>{{ tr('benchLab.buildSteps') }}</h4>
                    <div class="table-scroll">
                        <table>
                            <thead>
                                <tr>
                                    <th>#</th>
                                    <th>ID</th>
                                    <th>{{ tr('benchLab.hole') }}</th>
                                    <th>Z (mm)</th>
                                    <th>{{ tr('optical.mount') }}</th>
                                    <th>ω (mm)</th>
                                    <th>{{ tr('benchLab.instruction') }}</th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr
                                    v-for="s in guide.steps"
                                    :key="s.step"
                                    @click="emit('select', s.id)"
                                >
                                    <td>{{ s.step }}</td>
                                    <td>
                                        <b>{{ s.id }}</b>
                                    </td>
                                    <td>
                                        C{{ s.hole[0] }}, R{{ s.hole[1] }}
                                        <small class="note">
                                            (Δ{{ s.hole_offset.toFixed(1) }} mm)
                                        </small>
                                    </td>
                                    <td>{{ s.beam_height_z.toFixed(1) }}</td>
                                    <td>{{ s.mount_part ?? '—' }}</td>
                                    <td>{{ fmt(s.expected_beam_radius_mm, 2) }}</td>
                                    <td>{{ s.instruction }}</td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                </div>

                <div v-if="guide.sensitivities.length" class="lab-section">
                    <h4>{{ tr('benchLab.screwSensitivity') }}</h4>
                    <div class="table-scroll">
                        <table>
                            <thead>
                                <tr>
                                    <th>ID</th>
                                    <th>TPI</th>
                                    <th>mrad / ¼ turn</th>
                                    <th>{{ tr('benchLab.downstream') }}</th>
                                    <th>Δspot / ¼ turn</th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr
                                    v-for="sen in guide.sensitivities"
                                    :key="sen.element_id"
                                    @click="emit('select', sen.element_id)"
                                >
                                    <td>
                                        <b>{{ sen.element_id }}</b>
                                    </td>
                                    <td>{{ sen.screw_tpi }}</td>
                                    <td>{{ fmt(sen.mrad_per_quarter_turn, 3) }}</td>
                                    <td>
                                        <div v-for="t in sen.targets" :key="t.target_id">
                                            {{ t.target_id }}
                                            <span class="note"
                                                >({{ t.distance_mm.toFixed(0) }} mm)</span
                                            >
                                        </div>
                                        <span v-if="!sen.targets.length">—</span>
                                    </td>
                                    <td>
                                        <div v-for="t in sen.targets" :key="t.target_id">
                                            <b>{{ fmt(t.spot_shift_mm_per_quarter_turn, 3) }} mm</b>
                                        </div>
                                        <span v-if="!sen.targets.length">—</span>
                                    </td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                </div>

                <div v-if="guide.recovery" class="lab-section">
                    <h4>{{ tr('benchLab.recoverability') }}</h4>
                    <p class="note">
                        {{
                            tr('benchLab.recoveryRank', {
                                rank: guide.recovery.rank,
                                n: guide.recovery.actuators.length,
                                resolvable: guide.recovery.resolvable_rank,
                                cond:
                                    guide.recovery.condition_number === null
                                        ? '∞'
                                        : guide.recovery.condition_number.toExponential(2),
                            })
                        }}
                    </p>
                    <p v-if="guide.recovery.unresolved.length" class="note">
                        {{ tr('benchLab.unresolved') }}:
                        <b>{{ guide.recovery.unresolved.join(', ') }}</b>
                    </p>
                    <div class="table-scroll">
                        <table>
                            <thead>
                                <tr>
                                    <th>ID</th>
                                    <th>{{ tr('benchLab.unit') }}</th>
                                    <th>{{ tr('benchLab.travel') }}</th>
                                    <th>{{ tr('benchLab.hidden') }}</th>
                                    <th v-if="guide.recovery.simulation">
                                        {{ tr('benchLab.residual') }}
                                    </th>
                                    <th v-if="guide.recovery.monte_carlo">
                                        {{ tr('benchLab.mcRms') }}
                                    </th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr v-for="(a, i) in guide.recovery.actuators" :key="a.id">
                                    <td>
                                        <b>{{ a.id }}</b>
                                    </td>
                                    <td>{{ a.unit }}</td>
                                    <td>{{ fmt(a.travel[0], 2) }} … {{ fmt(a.travel[1], 2) }}</td>
                                    <td>{{ fmt(a.hidden, 3) }}</td>
                                    <td v-if="guide.recovery.simulation">
                                        {{ fmt(guide.recovery.simulation.residual[a.id] ?? 0, 4) }}
                                    </td>
                                    <td v-if="guide.recovery.monte_carlo">
                                        {{
                                            fmt(guide.recovery.monte_carlo.residual[i]?.rms ?? 0, 4)
                                        }}
                                    </td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                    <p v-if="guide.recovery.simulation" class="note">
                        {{
                            tr('benchLab.simulationSummary', {
                                found: guide.recovery.simulation.found
                                    ? tr('benchLab.beamFound')
                                    : tr('benchLab.beamLost'),
                                iterations: guide.recovery.simulation.iterations,
                                points: guide.recovery.simulation.scan?.points ?? 0,
                                rms:
                                    guide.recovery.simulation.readout_rms === null
                                        ? '—'
                                        : guide.recovery.simulation.readout_rms.toExponential(2),
                            })
                        }}
                        <template v-if="guide.recovery.simulation.saturated.length">
                            · {{ tr('benchLab.saturated') }}:
                            {{ guide.recovery.simulation.saturated.join(', ') }}</template
                        >
                    </p>
                    <p v-if="guide.recovery.monte_carlo" class="note">
                        {{
                            tr('benchLab.monteCarloSummary', {
                                seed: guide.recovery.monte_carlo.seed,
                                recovered: guide.recovery.monte_carlo.recovered,
                                samples: guide.recovery.monte_carlo.samples,
                                scanned: guide.recovery.monte_carlo.scanned,
                                lost: guide.recovery.monte_carlo.lost,
                            })
                        }}
                    </p>
                    <p class="note">
                        {{
                            tr('benchLab.recoveryAssumptions', {
                                stroke: guide.recovery.mount_stroke_mm,
                            })
                        }}
                    </p>
                </div>
            </template>
        </div>

        <!-- TAB 3: STANDARD LAB HARDWARE CATALOG -->
        <div v-else class="lab-body">
            <div class="controls" style="margin-bottom: 10px">
                <input
                    v-model="catalogQuery"
                    type="search"
                    :placeholder="tr('benchLab.searchCatalog')"
                    @input="loadCatalog"
                />
                <select v-model="catalogKind" @change="loadCatalog">
                    <option value="">{{ tr('benchLab.allKinds') }}</option>
                    <option value="mirror">{{ tr('bench.kinds.mirror') }}</option>
                    <option value="curved_mirror">{{ tr('bench.kinds.curved_mirror') }}</option>
                    <option value="lens">{{ tr('bench.kinds.lens') }}</option>
                    <option value="splitter">{{ tr('bench.kinds.splitter') }}</option>
                    <option value="pbs">{{ tr('bench.kinds.pbs') }}</option>
                    <option value="waveplate">{{ tr('bench.kinds.waveplate') }}</option>
                    <option value="polarizer">{{ tr('bench.kinds.polarizer') }}</option>
                    <option value="detector">{{ tr('bench.kinds.detector') }}</option>
                    <option value="aperture">{{ tr('bench.kinds.aperture') }}</option>
                    <option value="blocker">{{ tr('bench.kinds.blocker') }}</option>
                </select>
            </div>
            <p v-if="catalogError" role="alert" class="json-error">{{ catalogError }}</p>
            <div class="table-scroll">
                <table>
                    <thead>
                        <tr>
                            <th>{{ tr('benchLab.part') }}</th>
                            <th>{{ tr('bench.kind') }}</th>
                            <th>{{ tr('bench.aperture') }}</th>
                            <th>{{ tr('optical.mount') }}</th>
                            <th>{{ tr('benchLab.price') }}</th>
                            <th></th>
                        </tr>
                    </thead>
                    <tbody>
                        <tr v-for="item in catalogItems" :key="item.part">
                            <td>
                                <b>{{ item.part }}</b>
                                <div class="note">{{ item.name }}</div>
                            </td>
                            <td>{{ tr('bench.kinds.' + item.kind) }}</td>
                            <td>R {{ item.aperture }} mm</td>
                            <td>
                                {{ item.mount.part }}
                                <div class="note">
                                    {{ item.mount.base_size.join('×') }} mm ·
                                    {{ item.clamping_style }}
                                </div>
                            </td>
                            <td>${{ item.typical_price_usd }}</td>
                            <td>
                                <button
                                    type="button"
                                    class="small primary"
                                    @click="emit('addFromCatalog', item)"
                                >
                                    + {{ tr('benchLab.addToBench') }}
                                </button>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </div>
    </section>
</template>

<style scoped>
.stage-controls {
    margin: 6px 10px 10px;
    padding: 6px 10px;
    border: 1px solid var(--border);
    min-width: 0;
}
.stage-control {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
    margin: 4px 0;
}
.stage-control input[type='number'] {
    width: 7em;
}
.stage-control .json-error {
    flex-basis: 100%;
    margin: 0;
}
.lab-panel {
    margin-top: 10px;
}
.lab-tabs {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
    flex-wrap: wrap;
}
.lab-tabs button[role='tab'] {
    border: 1px solid transparent;
    background: transparent;
    padding: 5px 10px;
    font-size: 12px;
}
.lab-tabs button[role='tab'][aria-selected='true'] {
    background: var(--panel);
    border-color: var(--border);
    color: var(--accent);
    font-weight: 600;
}
.lab-body {
    padding: 10px 12px;
}
.lab-section {
    margin-top: 12px;
}
.lab-section h4 {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;
}
.lab-revision {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    color: var(--muted);
    font-size: 12px;
}
.modal-heatmap {
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
    font-size: 12px;
}
.modal-heatmap th,
.modal-heatmap td {
    border: 1px solid var(--border, #d0d7de);
    padding: 3px 8px;
    text-align: right;
}
.lab-readings {
    display: grid;
    gap: 6px;
    list-style: none;
    margin: 0;
    padding: 0;
}
.lab-readings li {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    align-items: baseline;
    padding: 6px 8px;
    border: 1px solid var(--border);
    background: var(--surface);
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
}
.lab-readings .failed-assertion {
    border-color: var(--danger);
}
.lab-readings .undecided-assertion {
    border-color: var(--warning);
}
.assertion-detail {
    flex-basis: 100%;
}
.arm-swatch {
    display: inline-block;
    width: 1em;
    height: 0.32em;
    vertical-align: middle;
}
.issue-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
}
.issue-row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 6px 8px;
    border: 1px solid var(--border);
    border-radius: 2px;
    background: var(--surface);
    font-size: 12px;
}
.issue-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
}
.ok-inline {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--positive);
}
.sweep-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 10px;
}
.sweep-controls label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
    color: var(--muted);
}
</style>
