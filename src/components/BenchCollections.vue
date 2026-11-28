<script setup lang="ts">
// Forms for the bench-level collections: height layers, periscopes, zones, stages,
// named branches and folds, assertions, relays and drawing annotations.
import { computed } from 'vue';
import { Minus, Plus } from 'lucide-vue-next';
import NumberField from './NumberField.vue';
import { tr } from '../i18n';
import type {
    Bench,
    BenchAssertion,
    BenchAssertionUnit,
    BenchBranch,
    BenchPort,
    BenchRelay,
    BenchRelayCheckKind,
    BenchZone,
} from '../bench';
import { benchElementPorts, benchPorts } from '../bench';
import {
    BENCH_COLLECTIONS,
    MAX_RELAY_CHECKS,
    type BenchCollection,
    addEntry,
    annotationTarget,
    assertionUnits,
    formatPoints,
    parseIds,
    parsePoints,
    periscopePairs,
    newEntry,
    assertionBranchChoices,
    canSetAssertionKind,
    entryUsers,
    removeEntry,
    renameEntry,
    setAnnotationTarget,
    setLayerHeight,
    setPeriscopePair,
    setAssertionKind,
    setAssertionQuantity,
    setStageMembers,
    setZoneShape,
    syncFoldInputs,
} from '../benchForms';

const props = defineProps<{ bench: Bench }>();
const emit = defineEmits<{ change: [] }>();

const ASSERTION_KINDS: BenchAssertion['kind'][] = [
    'equal_opl',
    'colinear',
    'dispersion',
    'parity',
    'image_rotation',
];
const CHECKS: BenchRelayCheckKind[] = ['conjugate', 'magnification', 'afocal', 'strict_4f'];

const elementIds = computed(() => props.bench.elements.map((e) => e.id));
const partIds = computed(() => [...elementIds.value, ...props.bench.sources.map((s) => s.id)]);
const branchIds = computed(() => (props.bench.branches ?? []).map((b) => b.id));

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
/** Rename an entry and its references; a refused ID puts the old one back in the field. */
function rename(collection: BenchCollection, index: number, event: Event): void {
    const input = event.target as HTMLInputElement;
    const id = input.value.trim();
    if (renameEntry(props.bench, collection as Exclude<BenchCollection, 'annotations'>, index, id))
        emit('change');
    else input.value = (list(collection)[index] as { id: string }).id;
}
/** "Used by …" while something refers to an entry, which keeps it from being removed. */
function usedBy(collection: BenchCollection, index: number): string | undefined {
    const users = entryUsers(props.bench, collection, index);
    return users.length ? tr('benchForms.usedBy', { ids: users.join(', ') }) : undefined;
}
function remove(collection: BenchCollection, index: number): void {
    if (removeEntry(props.bench, collection, index)) emit('change');
}
/** A branch or fold edit; folds then take the input their route now arrives at. */
function editRoute(change: () => void): void {
    edit(() => {
        change();
        syncFoldInputs(props.bench);
    });
}
/** Set a stage's members; a list that leaves it empty puts the old one back in the field. */
function setMembers(stage: NonNullable<Bench['stages']>[number], event: Event): void {
    const input = event.target as HTMLInputElement;
    if (setStageMembers(props.bench, stage, parseIds(input.value))) emit('change');
    else input.value = stage.members.join(', ');
}
function list(collection: BenchCollection): unknown[] {
    return (props.bench[collection] as unknown[] | undefined) ?? [];
}
/** Output ports of an element or source. */
function portsOf(id: string): string[] {
    const element = props.bench.elements.find((e) => e.id === id);
    return element ? benchElementPorts(element) : benchPorts('source');
}
/** An optional number: empty clears it. */
function setOptional<T extends object>(target: T, key: keyof T, event: Event): void {
    const raw = text(event).trim();
    const value = Number(raw);
    if (raw === '') delete target[key];
    else if (Number.isFinite(value)) (target as Record<keyof T, unknown>)[key] = value;
}
function setOptionalText<T extends object>(target: T, key: keyof T, value: string): void {
    if (value) (target as Record<keyof T, unknown>)[key] = value;
    else delete target[key];
}
function setFrom(branch: BenchBranch, element: string): void {
    branch.from = { element, port: portsOf(element)[0] ?? 'out' };
}
function formatVia(via: BenchPort[] | undefined): string {
    return (via ?? []).map((p) => `${p.element}:${p.port}`).join(', ');
}
function setVia(branch: BenchBranch, raw: string): void {
    const via = parseIds(raw).map((pair) => {
        const [element = '', port = ''] = pair.split(':');
        return { element, port };
    });
    if (via.length) branch.via = via;
    else delete branch.via;
}
function setColor(branch: BenchBranch, color: string | undefined): void {
    const style = { ...branch.style };
    if (color) style.color = color;
    else delete style.color;
    if (style.color || style.dash) branch.style = style;
    else delete branch.style;
}
function setDash(branch: BenchBranch, dash: boolean): void {
    const style: NonNullable<BenchBranch['style']> = { ...branch.style, dash };
    if (!dash) delete style.dash;
    if (style.color || style.dash) branch.style = style;
    else delete branch.style;
}
function setPolygon(zone: BenchZone, raw: string): void {
    const points = parsePoints(raw);
    if (points) zone.polygon_mm = points;
}
function setPzt(stage: NonNullable<Bench['stages']>[number], on: boolean): void {
    if (on) stage.pzt = { range_um: [0, 20], value_um: 0 };
    else delete stage.pzt;
}
function addCheck(relay: BenchRelay): void {
    relay.checks.push({ kind: 'conjugate', tolerance: 1 });
}
function setCheckKind(check: BenchRelay['checks'][number], kind: BenchRelayCheckKind): void {
    check.kind = kind;
    if (kind === 'magnification') check.target ??= 1;
    else delete check.target;
}
</script>

<template>
    <section class="bench-collections" :aria-label="tr('benchForms.collections')">
        <details
            v-for="collection in BENCH_COLLECTIONS"
            :key="collection"
            class="bench-collection"
            :data-collection="collection"
        >
            <summary>
                {{ tr(`benchForms.${collection}`) }}
                <span class="bench-collection-count">{{ list(collection).length }}</span>
            </summary>

            <template v-if="collection === 'layers'">
                <div v-for="(layer, i) in bench.layers ?? []" :key="i" class="bench-form-item">
                    <label>
                        ID
                        <input
                            type="text"
                            maxlength="64"
                            :value="layer.id"
                            @change="rename(collection, i, $event)"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.height') }}
                        <NumberField
                            :model-value="layer.height_mm"
                            @update:model-value="
                                (v: number) => edit(() => setLayerHeight(bench, layer, v))
                            "
                        />
                    </label>
                    <button
                        type="button"
                        class="small"
                        :aria-label="tr('benchForms.remove', { id: layer.id })"
                        :disabled="!!usedBy(collection, i)"
                        :title="usedBy(collection, i)"
                        @click="remove(collection, i)"
                    >
                        <Minus :size="12" />
                    </button>
                </div>
            </template>

            <template v-else-if="collection === 'periscopes'">
                <div
                    v-for="(periscope, i) in bench.periscopes ?? []"
                    :key="i"
                    class="bench-form-item"
                >
                    <label>
                        ID
                        <input
                            type="text"
                            maxlength="64"
                            :value="periscope.id"
                            @change="rename(collection, i, $event)"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.lower') }} → {{ tr('benchForms.upper') }}
                        <select
                            :value="`${periscope.lower}→${periscope.upper}`"
                            @change="
                                edit(() =>
                                    setPeriscopePair(
                                        bench,
                                        periscope,
                                        text($event).split('→') as [string, string],
                                    ),
                                )
                            "
                        >
                            <option
                                v-for="[lower, upper] in periscopePairs(bench, periscope)"
                                :key="`${lower}→${upper}`"
                                :value="`${lower}→${upper}`"
                            >
                                {{ lower }} → {{ upper }}
                            </option>
                        </select>
                    </label>
                    <button
                        type="button"
                        class="small"
                        :aria-label="tr('benchForms.remove', { id: periscope.id })"
                        :disabled="!!usedBy(collection, i)"
                        :title="usedBy(collection, i)"
                        @click="remove(collection, i)"
                    >
                        <Minus :size="12" />
                    </button>
                </div>
            </template>

            <template v-else-if="collection === 'zones'">
                <div v-for="(zone, i) in bench.zones ?? []" :key="i" class="bench-form-item">
                    <label>
                        ID
                        <input
                            type="text"
                            maxlength="64"
                            :value="zone.id"
                            @change="rename(collection, i, $event)"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.label') }}
                        <input
                            type="text"
                            maxlength="128"
                            :value="zone.label ?? ''"
                            @change="edit(() => setOptionalText(zone, 'label', text($event)))"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.shape') }}
                        <select
                            :value="zone.rect ? 'rect' : 'polygon'"
                            @change="
                                edit(() => setZoneShape(zone, text($event) as 'rect' | 'polygon'))
                            "
                        >
                            <option value="rect">{{ tr('benchForms.rect') }}</option>
                            <option value="polygon">{{ tr('benchForms.polygon') }}</option>
                        </select>
                    </label>
                    <template v-if="zone.rect">
                        <label v-for="corner in ['min', 'max'] as const" :key="corner">
                            {{ tr(`benchForms.${corner}`) }}
                            <span class="bench-form-pair">
                                <NumberField
                                    v-for="axis in [0, 1]"
                                    :key="axis"
                                    :aria-label="`${corner} ${'xy'[axis]}`"
                                    :model-value="zone.rect[corner][axis]!"
                                    @update:model-value="
                                        (v: number) => edit(() => (zone.rect![corner][axis] = v))
                                    "
                                />
                            </span>
                        </label>
                    </template>
                    <label v-else>
                        {{ tr('benchForms.points') }}
                        <input
                            type="text"
                            :placeholder="tr('benchForms.pointsHelp')"
                            :value="formatPoints(zone.polygon_mm ?? [])"
                            @change="edit(() => setPolygon(zone, text($event)))"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.members') }}
                        <input
                            type="text"
                            :placeholder="tr('benchForms.membersHelp')"
                            :value="(zone.members ?? []).join(', ')"
                            @change="
                                edit(() => {
                                    const ids = parseIds(text($event));
                                    if (ids.length) zone.members = ids;
                                    else delete zone.members;
                                })
                            "
                        />
                    </label>
                    <button
                        type="button"
                        class="small"
                        :aria-label="tr('benchForms.remove', { id: zone.id })"
                        :disabled="!!usedBy(collection, i)"
                        :title="usedBy(collection, i)"
                        @click="remove(collection, i)"
                    >
                        <Minus :size="12" />
                    </button>
                </div>
            </template>

            <template v-else-if="collection === 'stages'">
                <div v-for="(stage, i) in bench.stages ?? []" :key="i" class="bench-form-item">
                    <label>
                        ID
                        <input
                            type="text"
                            maxlength="64"
                            :value="stage.id"
                            @change="rename(collection, i, $event)"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.members') }}
                        <input
                            type="text"
                            :value="stage.members.join(', ')"
                            @change="setMembers(stage, $event)"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.axis') }}
                        <span class="bench-form-pair">
                            <NumberField
                                v-for="axis in [0, 1, 2]"
                                :key="axis"
                                :aria-label="`axis ${'xyz'[axis]}`"
                                :model-value="stage.axis[axis]!"
                                @update:model-value="
                                    (v: number) => edit(() => (stage.axis[axis] = v))
                                "
                            />
                        </span>
                    </label>
                    <label>
                        {{ tr('benchForms.travel') }}
                        <span class="bench-form-pair">
                            <NumberField
                                v-for="end in [0, 1]"
                                :key="end"
                                :aria-label="`travel ${end ? 'max' : 'min'}`"
                                :model-value="stage.travel[end]!"
                                @update:model-value="
                                    (v: number) => edit(() => (stage.travel[end] = v))
                                "
                            />
                        </span>
                    </label>
                    <label>
                        {{ tr('benchForms.position') }}
                        <NumberField
                            :model-value="stage.position_mm"
                            @update:model-value="(v: number) => edit(() => (stage.position_mm = v))"
                        />
                    </label>
                    <label>
                        <input
                            type="checkbox"
                            :checked="!!stage.pzt"
                            @change="edit(() => setPzt(stage, checked($event)))"
                        />
                        PZT
                    </label>
                    <template v-if="stage.pzt">
                        <label>
                            {{ tr('benchForms.pztRange') }}
                            <span class="bench-form-pair">
                                <NumberField
                                    v-for="end in [0, 1]"
                                    :key="end"
                                    :aria-label="`pzt ${end ? 'max' : 'min'}`"
                                    :model-value="stage.pzt.range_um[end]!"
                                    @update:model-value="
                                        (v: number) => edit(() => (stage.pzt!.range_um[end] = v))
                                    "
                                />
                            </span>
                        </label>
                        <label>
                            {{ tr('benchForms.pztValue') }}
                            <NumberField
                                :model-value="stage.pzt.value_um"
                                @update:model-value="
                                    (v: number) => edit(() => (stage.pzt!.value_um = v))
                                "
                            />
                        </label>
                    </template>
                    <button
                        type="button"
                        class="small"
                        :aria-label="tr('benchForms.remove', { id: stage.id })"
                        :disabled="!!usedBy(collection, i)"
                        :title="usedBy(collection, i)"
                        @click="remove(collection, i)"
                    >
                        <Minus :size="12" />
                    </button>
                </div>
            </template>

            <template v-else-if="collection === 'branches' || collection === 'folds'">
                <div
                    v-for="(branch, i) in (bench[collection] ?? []) as BenchBranch[]"
                    :key="i"
                    class="bench-form-item"
                >
                    <label>
                        ID
                        <input
                            type="text"
                            maxlength="64"
                            :value="branch.id"
                            @change="rename(collection, i, $event)"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.from') }}
                        <span class="bench-form-pair">
                            <select
                                :aria-label="tr('benchForms.from')"
                                :value="branch.from.element"
                                @change="editRoute(() => setFrom(branch, text($event)))"
                            >
                                <option v-for="id in partIds" :key="id" :value="id">
                                    {{ id }}
                                </option>
                            </select>
                            <select
                                :aria-label="tr('benchForms.port')"
                                :value="branch.from.port"
                                @change="editRoute(() => (branch.from.port = text($event)))"
                            >
                                <option
                                    v-for="port in portsOf(branch.from.element)"
                                    :key="port"
                                    :value="port"
                                >
                                    {{ port }}
                                </option>
                            </select>
                        </span>
                    </label>
                    <label>
                        {{ tr('benchForms.to') }}
                        <span class="bench-form-pair">
                            <select
                                :aria-label="tr('benchForms.to')"
                                :value="branch.to.element"
                                @change="editRoute(() => (branch.to.element = text($event)))"
                            >
                                <option v-for="id in elementIds" :key="id" :value="id">
                                    {{ id }}
                                </option>
                            </select>
                            <input
                                type="text"
                                maxlength="32"
                                :aria-label="tr('benchForms.port')"
                                :value="branch.to.port"
                                :readonly="collection === 'folds'"
                                :title="
                                    collection === 'folds' ? tr('benchForms.foldInput') : undefined
                                "
                                @change="editRoute(() => (branch.to.port = text($event) || 'in'))"
                            />
                        </span>
                    </label>
                    <label>
                        {{ tr('benchForms.via') }}
                        <input
                            type="text"
                            :placeholder="tr('benchForms.viaHelp')"
                            :value="formatVia(branch.via)"
                            @change="editRoute(() => setVia(branch, text($event)))"
                        />
                    </label>
                    <template v-if="collection === 'branches'">
                        <label>
                            {{ tr('benchForms.color') }}
                            <span class="bench-form-pair">
                                <input
                                    type="color"
                                    :value="branch.style?.color ?? '#007c91'"
                                    @change="editRoute(() => setColor(branch, text($event)))"
                                />
                                <button
                                    v-if="branch.style?.color"
                                    type="button"
                                    class="small"
                                    :aria-label="tr('benchForms.clearColor')"
                                    @click="editRoute(() => setColor(branch, undefined))"
                                >
                                    ×
                                </button>
                            </span>
                        </label>
                        <label>
                            <input
                                type="checkbox"
                                :checked="!!branch.style?.dash"
                                @change="editRoute(() => setDash(branch, checked($event)))"
                            />
                            {{ tr('benchForms.dotted') }}
                        </label>
                    </template>
                    <button
                        type="button"
                        class="small"
                        :aria-label="tr('benchForms.remove', { id: branch.id })"
                        :disabled="!!usedBy(collection, i)"
                        :title="usedBy(collection, i)"
                        @click="remove(collection, i)"
                    >
                        <Minus :size="12" />
                    </button>
                </div>
            </template>

            <template v-else-if="collection === 'assertions'">
                <div
                    v-for="(assertion, i) in bench.assertions ?? []"
                    :key="i"
                    class="bench-form-item"
                >
                    <label>
                        ID
                        <input
                            type="text"
                            maxlength="64"
                            :value="assertion.id"
                            @change="rename(collection, i, $event)"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.kind') }}
                        <select
                            :value="assertion.kind"
                            @change="
                                edit(() =>
                                    setAssertionKind(
                                        bench,
                                        assertion,
                                        text($event) as BenchAssertion['kind'],
                                    ),
                                )
                            "
                        >
                            <option
                                v-for="kind in ASSERTION_KINDS"
                                :key="kind"
                                :value="kind"
                                :disabled="!canSetAssertionKind(bench, assertion, kind)"
                                :title="
                                    canSetAssertionKind(bench, assertion, kind)
                                        ? undefined
                                        : tr('benchForms.needTwoBranches')
                                "
                            >
                                {{ kind }}
                            </option>
                        </select>
                    </label>
                    <label v-for="slot in [0, 1] as const" :key="slot">
                        {{ tr('benchForms.branch', { n: slot + 1 }) }}
                        <select
                            :value="assertion.branches[slot]"
                            @change="edit(() => (assertion.branches[slot] = text($event)))"
                        >
                            <option
                                v-for="id in assertionBranchChoices(bench, assertion, slot)"
                                :key="id"
                                :value="id"
                            >
                                {{ id }}
                            </option>
                        </select>
                    </label>
                    <label>
                        {{ tr('benchForms.target') }}
                        <NumberField
                            :model-value="assertion.target"
                            @update:model-value="
                                (v: number) =>
                                    edit(
                                        () =>
                                            (assertion.target =
                                                assertion.kind === 'parity' ? (v ? 1 : 0) : v),
                                    )
                            "
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.unit') }}
                        <select
                            :value="assertion.unit"
                            @change="
                                edit(() => (assertion.unit = text($event) as BenchAssertionUnit))
                            "
                        >
                            <option
                                v-for="unit in assertionUnits(assertion)"
                                :key="unit"
                                :value="unit"
                            >
                                {{ unit }}
                            </option>
                        </select>
                    </label>
                    <label>
                        {{ tr('benchForms.tolerance') }}
                        <NumberField
                            :model-value="assertion.tolerance"
                            @update:model-value="
                                (v: number) => edit(() => (assertion.tolerance = v))
                            "
                        />
                    </label>
                    <template v-if="assertion.kind === 'dispersion'">
                        <label>
                            {{ tr('benchForms.band') }}
                            <span class="bench-form-pair">
                                <NumberField
                                    v-for="end in [0, 1]"
                                    :key="end"
                                    :aria-label="`band ${end ? 'max' : 'min'}`"
                                    :model-value="(assertion.band_nm ?? [600, 700])[end]!"
                                    @update:model-value="
                                        (v: number) =>
                                            edit(() => {
                                                assertion.band_nm ??= [600, 700];
                                                assertion.band_nm[end] = v;
                                            })
                                    "
                                />
                            </span>
                        </label>
                        <label>
                            {{ tr('benchForms.quantity') }}
                            <select
                                :value="assertion.quantity ?? 'group_delay'"
                                @change="
                                    edit(() =>
                                        setAssertionQuantity(
                                            assertion,
                                            text($event) as 'phase' | 'group_delay',
                                        ),
                                    )
                                "
                            >
                                <option value="group_delay">group_delay</option>
                                <option value="phase">phase</option>
                            </select>
                        </label>
                    </template>
                    <button
                        type="button"
                        class="small"
                        :aria-label="tr('benchForms.remove', { id: assertion.id })"
                        :disabled="!!usedBy(collection, i)"
                        :title="usedBy(collection, i)"
                        @click="remove(collection, i)"
                    >
                        <Minus :size="12" />
                    </button>
                </div>
            </template>

            <template v-else-if="collection === 'relays'">
                <div v-for="(relay, i) in bench.relays ?? []" :key="i" class="bench-form-item">
                    <label>
                        ID
                        <input
                            type="text"
                            maxlength="64"
                            :value="relay.id"
                            @change="rename(collection, i, $event)"
                        />
                    </label>
                    <label>
                        {{ tr('benchForms.branch', { n: '' }) }}
                        <select
                            :value="relay.branch"
                            @change="edit(() => (relay.branch = text($event)))"
                        >
                            <option v-for="id in branchIds" :key="id" :value="id">{{ id }}</option>
                        </select>
                    </label>
                    <label
                        v-for="key in ['object_distance_mm', 'image_distance_mm'] as const"
                        :key="key"
                    >
                        {{ tr(`benchForms.${key}`) }}
                        <input
                            type="number"
                            step="any"
                            :placeholder="tr('benchForms.optional')"
                            :value="relay[key] ?? ''"
                            @change="edit(() => setOptional(relay, key, $event))"
                        />
                    </label>
                    <label v-for="key in ['pupil_stop', 'pupil_target'] as const" :key="key">
                        {{ tr(`benchForms.${key}`) }}
                        <select
                            :value="relay[key] ?? ''"
                            @change="edit(() => setOptionalText(relay, key, text($event)))"
                        >
                            <option value="">{{ tr('benchForms.automatic') }}</option>
                            <option v-for="id in partIds" :key="id" :value="id">{{ id }}</option>
                        </select>
                    </label>
                    <div
                        v-for="(check, k) in relay.checks"
                        :key="k"
                        class="bench-form-subitem"
                        :data-check="check.kind"
                    >
                        <select
                            :aria-label="tr('benchForms.check')"
                            :value="check.kind"
                            @change="
                                edit(() => setCheckKind(check, text($event) as BenchRelayCheckKind))
                            "
                        >
                            <option v-for="kind in CHECKS" :key="kind" :value="kind">
                                {{ kind }}
                            </option>
                        </select>
                        <NumberField
                            v-if="check.kind === 'magnification'"
                            :aria-label="tr('benchForms.target')"
                            :model-value="check.target ?? 1"
                            @update:model-value="(v: number) => edit(() => (check.target = v))"
                        />
                        <NumberField
                            :aria-label="tr('benchForms.tolerance')"
                            :model-value="check.tolerance"
                            @update:model-value="(v: number) => edit(() => (check.tolerance = v))"
                        />
                        <button
                            type="button"
                            class="small"
                            :aria-label="tr('benchForms.removeCheck')"
                            @click="edit(() => relay.checks.splice(k, 1))"
                        >
                            <Minus :size="12" />
                        </button>
                    </div>
                    <button
                        type="button"
                        class="small"
                        :disabled="relay.checks.length >= MAX_RELAY_CHECKS"
                        @click="edit(() => addCheck(relay))"
                    >
                        <Plus :size="12" /> {{ tr('benchForms.addCheck') }}
                    </button>
                    <button
                        type="button"
                        class="small"
                        :aria-label="tr('benchForms.remove', { id: relay.id })"
                        :disabled="!!usedBy(collection, i)"
                        :title="usedBy(collection, i)"
                        @click="remove(collection, i)"
                    >
                        <Minus :size="12" />
                    </button>
                </div>
            </template>

            <template v-else-if="collection === 'annotations'">
                <div
                    v-for="(annotation, i) in bench.annotations ?? []"
                    :key="i"
                    class="bench-form-item"
                >
                    <label>
                        {{ tr('benchForms.target') }}
                        <span class="bench-form-pair">
                            <select
                                :aria-label="tr('benchForms.targetKind')"
                                :value="annotationTarget(annotation)[0]"
                                @change="
                                    edit(() => {
                                        const kind = text($event) as 'element' | 'branch';
                                        setAnnotationTarget(
                                            annotation,
                                            kind,
                                            (kind === 'element' ? partIds : branchIds)[0] ?? '',
                                        );
                                    })
                                "
                            >
                                <option value="element">{{ tr('benchForms.part') }}</option>
                                <option value="branch" :disabled="!branchIds.length">
                                    {{ tr('benchForms.branch', { n: '' }) }}
                                </option>
                            </select>
                            <select
                                :aria-label="tr('benchForms.target')"
                                :value="annotationTarget(annotation)[1]"
                                @change="
                                    edit(() =>
                                        setAnnotationTarget(
                                            annotation,
                                            annotationTarget(annotation)[0],
                                            text($event),
                                        ),
                                    )
                                "
                            >
                                <option
                                    v-for="id in annotationTarget(annotation)[0] === 'element'
                                        ? partIds
                                        : branchIds"
                                    :key="id"
                                    :value="id"
                                >
                                    {{ id }}
                                </option>
                            </select>
                        </span>
                    </label>
                    <label>
                        {{ tr('benchForms.text') }}
                        <input
                            type="text"
                            maxlength="256"
                            :value="annotation.text"
                            @change="edit(() => (annotation.text = text($event)))"
                        />
                    </label>
                    <button
                        type="button"
                        class="small"
                        :aria-label="tr('benchForms.remove', { id: annotation.text })"
                        :disabled="!!usedBy(collection, i)"
                        :title="usedBy(collection, i)"
                        @click="remove(collection, i)"
                    >
                        <Minus :size="12" />
                    </button>
                </div>
            </template>

            <button
                type="button"
                class="small"
                :data-add="collection"
                :disabled="newEntry(bench, collection) === null"
                @click="edit(() => addEntry(bench, collection))"
            >
                <Plus :size="12" /> {{ tr('benchForms.add') }}
            </button>
        </details>
    </section>
</template>

<style scoped>
.bench-collections {
    display: grid;
    gap: 4px;
}
.bench-collection summary {
    cursor: pointer;
    font-weight: 600;
}
.bench-collection-count {
    margin-left: 6px;
    opacity: 0.6;
    font-weight: 400;
}
.bench-form-item {
    display: grid;
    gap: 4px;
    padding: 6px 0;
    border-bottom: 1px solid var(--border, #d9e2ec);
}
.bench-form-subitem,
.bench-form-pair {
    display: flex;
    gap: 4px;
    align-items: center;
}
.bench-form-pair > * {
    min-width: 0;
    flex: 1;
}
</style>
