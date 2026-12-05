<script setup lang="ts">
// Substrate, phase plate and sub-aperture regions of the selected element.
import { computed, ref, watch } from 'vue';
import { getActivePinia } from 'pinia';
import { Minus, Plus } from 'lucide-vue-next';
import { callTool, errorMessage } from '../api';
import NumberField from './NumberField.vue';
import { tr } from '../i18n';
import { nmToSpectral, spectralToNm, spectralUnitLabel } from '../spectral';
import { usePreferencesStore } from '../stores/preferences';
import type {
    Bench,
    BenchElement,
    BenchRegion,
    BenchSolveLensResult,
    SolveLensMode,
    Vec3,
} from '../bench';
import {
    REGION_KINDS,
    TRANSMISSIVE_KINDS,
    addRegion,
    canSetPhaseUnit,
    regionBlock,
    regionUsers,
    removeRegion,
    renameRegion,
    setPhase,
    setPhaseUnit,
    setRegionShape,
    setSplitterPhase,
    setSubstrate,
    splitterPassive,
} from '../benchForms';

const props = defineProps<{ bench: Bench; element: BenchElement; readonly?: boolean }>();
const emit = defineEmits<{ change: [] }>();

const transmissive = computed(() => TRANSMISSIVE_KINDS.includes(props.element.kind));
const regional = computed(() => REGION_KINDS.includes(props.element.kind));
const coated = computed(() => props.element.kind === 'splitter' || props.element.kind === 'pbs');
const blocked = computed(() => regionBlock(props.bench, props.element));
const phaseUnit = computed(() => (props.element.phase?.radians != null ? 'radians' : 'waves'));
const passive = computed(() =>
    splitterPassive(
        props.element,
        props.bench.sources.map((s) => s.wavelength),
    ),
);

const activePinia = getActivePinia();
const preferences = activePinia ? usePreferencesStore(activePinia) : null;
const spectralUnit = computed(() => preferences?.preferences.display.spectralUnit ?? 'nm');
const isLens = computed(() => props.element.kind === 'lens');
const isSolvableLens = computed(
    () => props.element.kind === 'lens' || props.element.kind === 'curved_mirror',
);
const acceptsCone = computed(
    () => props.element.kind === 'detector' || props.element.kind === 'aperture',
);
const targetCandidates = computed(() =>
    props.bench.elements.filter((e) => e.id !== props.element.id),
);
const solveMode = ref<SolveLensMode>('collimate');
const solveTargetId = ref('');
const solveBusy = ref(false);
const solveError = ref('');
const solvePreview = ref<BenchSolveLensResult | null>(null);
watch(
    () => props.element.id,
    () => {
        solvePreview.value = null;
        solveError.value = '';
        solveTargetId.value = targetCandidates.value[0]?.id ?? '';
    },
    { immediate: true },
);
function setDispersion(on: boolean): void {
    if (on) {
        props.element.dispersion = {
            material: 'N-BK7_SCHOTT',
            reference_wavelength_nm: props.bench.sources[0]?.wavelength ?? 587.5618,
        };
    } else {
        delete props.element.dispersion;
    }
}
function dispRefDisplay(nm: number): number {
    const v = nmToSpectral(nm, spectralUnit.value);
    return Number.isFinite(v) ? Number(v.toPrecision(8)) : nm;
}
function setDispRef(raw: number): void {
    const nm = spectralToNm(raw, spectralUnit.value);
    if (props.element.dispersion && Number.isFinite(nm) && nm >= 100 && nm <= 20000) {
        props.element.dispersion.reference_wavelength_nm = Number(nm.toPrecision(10));
    }
}
function setAcceptanceFNumber(raw: string): void {
    const t = raw.trim();
    if (!t) {
        delete props.element.acceptance_f_number;
        return;
    }
    const n = Number(t);
    if (Number.isFinite(n) && n >= 0.5 && n <= 1000) {
        props.element.acceptance_f_number = n;
    }
}
async function previewSolveLens(): Promise<void> {
    solveBusy.value = true;
    solveError.value = '';
    solvePreview.value = null;
    try {
        const res = await callTool('bench_solve_lens', {
            lens_id: props.element.id,
            mode: solveMode.value,
            ...(solveMode.value === 'focus_at' && solveTargetId.value
                ? { target_element_id: solveTargetId.value }
                : {}),
            bench: props.bench,
            apply: false,
        });
        solvePreview.value = res;
    } catch (e) {
        solveError.value = errorMessage(e);
    } finally {
        solveBusy.value = false;
    }
}
function applySolvePreview(): void {
    const res = solvePreview.value;
    if (!res) return;
    props.element.position = [...res.new_position] as Vec3;
    solvePreview.value = null;
    emit('change');
}

function edit(change: () => void): void {
    change();
    emit('change');
}
function text(event: Event): string {
    return (event.target as HTMLInputElement | HTMLSelectElement).value;
}
function checked(event: Event): boolean {
    return (event.target as HTMLInputElement).checked;
}
/** Rename a region; a name the engine refuses puts the old one back in the field. */
function setPort(region: BenchRegion, event: Event): void {
    const input = event.target as HTMLInputElement;
    if (renameRegion(props.bench, props.element, region, input.value.trim())) emit('change');
    else input.value = region.port;
}
/** Restate the phase in another unit; one out of the engine's range puts the old unit back. */
function setUnit(event: Event): void {
    const select = event.target as HTMLSelectElement;
    if (setPhaseUnit(props.element.phase!, select.value as 'radians' | 'waves')) emit('change');
    else select.value = phaseUnit.value;
}
function setNormal(region: BenchRegion, on: boolean): void {
    if (on) region.normal = [1, 0, 0];
    else delete region.normal;
}
</script>

<template>
    <div class="bench-element-forms">
        <fieldset v-if="isLens" class="bench-form" data-form="dispersion">
            <legend>
                <label>
                    <input
                        type="checkbox"
                        :disabled="readonly"
                        :checked="!!element.dispersion"
                        @change="edit(() => setDispersion(checked($event)))"
                    />
                    {{ tr('benchLab.lensDispersion') }}
                </label>
            </legend>
            <template v-if="element.dispersion">
                <label>
                    {{ tr('benchLab.dispersionMaterial') }}
                    <input
                        type="text"
                        :disabled="readonly"
                        :value="element.dispersion.material"
                        @change="
                            edit(() => {
                                if (element.dispersion)
                                    element.dispersion.material = text($event).trim();
                            })
                        "
                    />
                </label>
                <label>
                    {{ tr('benchLab.dispersionRefWl') }} ({{ spectralUnitLabel(spectralUnit) }})
                    <NumberField
                        :model-value="dispRefDisplay(element.dispersion.reference_wavelength_nm)"
                        :readonly="readonly"
                        @update:model-value="(v: number) => edit(() => setDispRef(v))"
                    />
                </label>
            </template>
        </fieldset>

        <fieldset v-if="acceptsCone" class="bench-form" data-form="acceptance">
            <legend>{{ tr('benchLab.acceptanceFNumber') }}</legend>
            <label>
                f/#
                <input
                    type="text"
                    inputmode="decimal"
                    placeholder="9.7"
                    :disabled="readonly"
                    :value="element.acceptance_f_number ?? ''"
                    @change="edit(() => setAcceptanceFNumber(text($event)))"
                />
            </label>
        </fieldset>

        <fieldset v-if="isSolvableLens && !readonly" class="bench-form" data-form="solve-lens">
            <legend>{{ tr('benchLab.solveLens') }}</legend>
            <div class="solve-row">
                <select v-model="solveMode" class="small">
                    <option value="collimate">{{ tr('benchLab.solveModeCollimate') }}</option>
                    <option value="focus_at">{{ tr('benchLab.solveModeFocusAt') }}</option>
                </select>
                <select
                    v-if="solveMode === 'focus_at'"
                    v-model="solveTargetId"
                    class="small"
                    :aria-label="tr('benchLab.solveTarget')"
                >
                    <option v-for="t in targetCandidates" :key="t.id" :value="t.id">
                        {{ t.id }}
                    </option>
                </select>
                <button type="button" class="small" :disabled="solveBusy" @click="previewSolveLens">
                    {{ tr('benchLab.solvePreview') }}
                </button>
            </div>
            <p v-if="solveError" class="bench-form-warning" role="alert">{{ solveError }}</p>
            <div v-if="solvePreview" class="solve-preview">
                <p class="note">
                    {{
                        tr('benchLab.solveSummary', {
                            delta: solvePreview.delta_mm.toFixed(2),
                            focal: solvePreview.effective_focal_mm.toFixed(2),
                            wt: (solvePreview.output_waist_mm[0] * 1000).toFixed(1),
                            ws: (solvePreview.output_waist_mm[1] * 1000).toFixed(1),
                            dt: solvePreview.output_divergence_mrad[0].toFixed(2),
                            ds: solvePreview.output_divergence_mrad[1].toFixed(2),
                        })
                    }}
                </p>
                <p v-if="solvePreview.approximate" class="bench-form-warning">
                    {{ tr('benchLab.solveApproxWarn') }}
                </p>
                <button type="button" class="small primary" @click="applySolvePreview">
                    {{ tr('benchLab.solveApply') }}
                </button>
            </div>
        </fieldset>

        <fieldset v-if="transmissive" class="bench-form" data-form="substrate">
            <legend>
                <label>
                    <input
                        type="checkbox"
                        :disabled="readonly"
                        :checked="!!element.substrate"
                        @change="edit(() => setSubstrate(element, checked($event)))"
                    />
                    {{ tr('benchForms.substrate') }}
                </label>
            </legend>
            <template v-if="element.substrate">
                <label>
                    {{ tr('benchForms.material') }}
                    <input
                        type="text"
                        maxlength="128"
                        :readonly="readonly"
                        :value="element.substrate.material"
                        @change="edit(() => (element.substrate!.material = text($event)))"
                    />
                </label>
                <label>
                    {{ tr('benchForms.thickness') }}
                    <NumberField
                        :model-value="element.substrate.thickness_mm"
                        :readonly="readonly"
                        @update:model-value="
                            (v: number) => edit(() => (element.substrate!.thickness_mm = v))
                        "
                    />
                </label>
                <label>
                    {{ tr('benchForms.wedge') }}
                    <NumberField
                        :model-value="element.substrate.wedge_deg ?? 0"
                        :readonly="readonly"
                        @update:model-value="
                            (v: number) =>
                                edit(() => {
                                    if (v) element.substrate!.wedge_deg = v;
                                    else delete element.substrate!.wedge_deg;
                                })
                        "
                    />
                </label>
                <label v-if="coated">
                    {{ tr('benchForms.coatedFace') }}
                    <select
                        :disabled="readonly"
                        :value="element.substrate.coated_face ?? 'front'"
                        @change="
                            edit(
                                () =>
                                    (element.substrate!.coated_face = text($event) as
                                        | 'front'
                                        | 'back'),
                            )
                        "
                    >
                        <option value="front">{{ tr('benchForms.front') }}</option>
                        <option value="back">{{ tr('benchForms.back') }}</option>
                    </select>
                </label>
            </template>
        </fieldset>

        <fieldset v-if="transmissive" class="bench-form" data-form="phase">
            <legend>
                <label>
                    <input
                        type="checkbox"
                        :disabled="readonly"
                        :checked="!!element.phase"
                        @change="edit(() => setPhase(element, checked($event)))"
                    />
                    {{ tr('benchForms.phase') }}
                </label>
            </legend>
            <template v-if="element.phase">
                <label>
                    {{ tr('benchForms.phaseUnit') }}
                    <select :disabled="readonly" :value="phaseUnit" @change="setUnit($event)">
                        <option
                            v-for="unit in ['waves', 'radians'] as const"
                            :key="unit"
                            :value="unit"
                            :disabled="!canSetPhaseUnit(element.phase, unit)"
                            :title="
                                canSetPhaseUnit(element.phase, unit)
                                    ? undefined
                                    : tr('benchForms.phaseRange')
                            "
                        >
                            {{ tr(`benchForms.${unit}`) }}
                        </option>
                    </select>
                </label>
                <label>
                    {{ tr('benchForms.phaseValue') }}
                    <NumberField
                        :model-value="element.phase.radians ?? element.phase.waves ?? 0"
                        :readonly="readonly"
                        @update:model-value="
                            (v: number) => edit(() => (element.phase![phaseUnit] = v))
                        "
                    />
                </label>
                <label>
                    {{ tr('benchForms.atWavelength') }}
                    <NumberField
                        :model-value="element.phase.at_wavelength_nm"
                        :readonly="readonly"
                        @update:model-value="
                            (v: number) => edit(() => (element.phase!.at_wavelength_nm = v))
                        "
                    />
                </label>
            </template>
        </fieldset>

        <fieldset v-if="coated" class="bench-form" data-form="splitter-phase">
            <legend>
                <label>
                    <input
                        type="checkbox"
                        :disabled="readonly"
                        :checked="!!element.splitter_phase"
                        @change="edit(() => setSplitterPhase(element, checked($event)))"
                    />
                    {{ tr('benchForms.splitterPhase') }}
                </label>
            </legend>
            <template v-if="element.splitter_phase">
                <label v-for="port in ['reflected_rad', 'transmitted_rad'] as const" :key="port">
                    {{ tr(`benchForms.${port}`) }}
                    <NumberField
                        :model-value="element.splitter_phase[port]"
                        :readonly="readonly"
                        @update:model-value="
                            (v: number) => edit(() => (element.splitter_phase![port] = v))
                        "
                    />
                </label>
            </template>
            <small v-else class="note">{{ tr('benchForms.symmetricSplitter') }}</small>
            <small v-if="!passive" class="bench-form-warning" data-passive>{{
                tr('benchForms.notPassive')
            }}</small>
        </fieldset>

        <fieldset v-if="regional" class="bench-form" data-form="regions">
            <legend>{{ tr('benchForms.regions') }}</legend>
            <div
                v-for="(region, i) in element.regions ?? []"
                :key="i"
                class="bench-form-item"
                :data-region="region.port"
            >
                <label>
                    {{ tr('benchForms.port') }}
                    <input
                        type="text"
                        maxlength="32"
                        :readonly="readonly"
                        :value="region.port"
                        @change="setPort(region, $event)"
                    />
                </label>
                <label>
                    {{ tr('benchForms.shape') }}
                    <select
                        :disabled="readonly"
                        :value="region.shape.kind"
                        @change="
                            edit(() => setRegionShape(region, text($event) as 'circle' | 'rect'))
                        "
                    >
                        <option value="circle">{{ tr('benchForms.circle') }}</option>
                        <option value="rect">{{ tr('benchForms.rect') }}</option>
                    </select>
                </label>
                <label v-for="axis in [0, 1]" :key="'c' + axis">
                    {{ tr(axis ? 'benchForms.centerZ' : 'benchForms.centerY') }}
                    <NumberField
                        :model-value="region.shape.center[axis]!"
                        :readonly="readonly"
                        @update:model-value="
                            (v: number) => edit(() => (region.shape.center[axis] = v))
                        "
                    />
                </label>
                <label v-if="region.shape.kind === 'circle'">
                    {{ tr('benchForms.radius') }}
                    <NumberField
                        :model-value="region.shape.radius"
                        :readonly="readonly"
                        @update:model-value="
                            (v: number) =>
                                edit(() => {
                                    if (region.shape.kind === 'circle') region.shape.radius = v;
                                })
                        "
                    />
                </label>
                <template v-else>
                    <label v-for="axis in [0, 1]" :key="'s' + axis">
                        {{ tr(axis ? 'benchForms.sizeZ' : 'benchForms.sizeY') }}
                        <NumberField
                            :model-value="region.shape.size[axis]!"
                            :readonly="readonly"
                            @update:model-value="
                                (v: number) =>
                                    edit(() => {
                                        if (region.shape.kind === 'rect')
                                            region.shape.size[axis] = v;
                                    })
                            "
                        />
                    </label>
                </template>
                <label>
                    {{ tr('benchForms.transmittance') }}
                    <NumberField
                        :model-value="region.transmittance ?? 1"
                        :readonly="readonly"
                        @update:model-value="(v: number) => edit(() => (region.transmittance = v))"
                    />
                </label>
                <template v-if="element.kind === 'mirror'">
                    <label>
                        <input
                            type="checkbox"
                            :disabled="readonly"
                            :checked="!!region.normal"
                            @change="edit(() => setNormal(region, checked($event)))"
                        />
                        {{ tr('benchForms.facetNormal') }}
                    </label>
                    <template v-if="region.normal">
                        <label v-for="axis in [0, 1, 2]" :key="'n' + axis">
                            {{ 'xyz'[axis] }}
                            <NumberField
                                :model-value="region.normal[axis]!"
                                :readonly="readonly"
                                @update:model-value="
                                    (v: number) => edit(() => ((region.normal as Vec3)[axis] = v))
                                "
                            />
                        </label>
                    </template>
                </template>
                <button
                    type="button"
                    class="small"
                    :disabled="readonly || regionUsers(bench, element, i).length > 0"
                    :title="
                        regionUsers(bench, element, i).length
                            ? tr('benchForms.usedBy', {
                                  ids: regionUsers(bench, element, i).join(', '),
                              })
                            : undefined
                    "
                    :aria-label="tr('benchForms.removeRegion', { port: region.port })"
                    @click="removeRegion(bench, element, i) && emit('change')"
                >
                    <Minus :size="12" />
                </button>
            </div>
            <button
                type="button"
                class="small"
                :disabled="readonly || !!blocked"
                :title="blocked ? tr(`benchForms.${blocked}`) : undefined"
                @click="addRegion(bench, element) && emit('change')"
            >
                <Plus :size="12" /> {{ tr('benchForms.addRegion') }}
            </button>
        </fieldset>
    </div>
</template>

<style scoped>
.bench-form-warning {
    color: var(--warning);
}
.solve-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
}
.solve-preview {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 8px;
}
</style>
