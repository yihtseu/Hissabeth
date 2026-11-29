<script setup lang="ts">
import { computed } from 'vue';
import { tr } from '../i18n';
import { usePreferencesStore } from '../stores/preferences';
const preferences = usePreferencesStore();
import type { Paraxial, SpotDiagram } from '../types';

const props = defineProps<{ paraxial: Paraxial; spot: SpotDiagram | null; compact?: boolean }>();

const fixed = (v: number | null, _digits: number): string =>
    v === null ? tr('common.dash') : v.toFixed(preferences.preferences.display.decimals);
const rmsSpot = computed(() =>
    props.spot ? `${(props.spot.rms_radius * 1000).toFixed(2)} µm` : tr('common.dash'),
);
const petzvalSum = computed(
    () =>
        props.paraxial.petzval_sum?.toPrecision(preferences.preferences.display.decimals + 1) ??
        tr('common.dash'),
);
</script>

<template>
    <dl v-if="compact" class="metrics metrics-compact" :aria-label="tr('metrics.label')">
        <div>
            <dt :title="tr('metrics.eflTip', { basis: paraxial.matrix_basis })">
                {{ tr('metrics.efl') }}
            </dt>
            <dd>{{ fixed(paraxial.efl, 3) }} <small>mm</small></dd>
        </div>
        <div>
            <dt :title="tr('metrics.wfnTip')">{{ tr('metrics.wfn') }}</dt>
            <dd>ƒ / {{ fixed(paraxial.f_number, 2) }}</dd>
        </div>
        <div>
            <dt>{{ tr('metrics.rmsSpot') }}</dt>
            <dd>{{ rmsSpot }}</dd>
        </div>
    </dl>
    <dl v-else class="metrics" :aria-label="tr('metrics.label')">
        <div>
            <dt :title="tr('metrics.eflTip', { basis: paraxial.matrix_basis })">
                {{ tr('metrics.efl') }}
            </dt>
            <dd>
                <span class="metric-val">{{ fixed(paraxial.efl, 3) }}</span>
                <small class="metric-sub">{{ tr('metrics.eflUnit') }}</small>
            </dd>
        </div>
        <div>
            <dt :title="tr('metrics.bflTip')">
                {{ tr('metrics.bfl') }}
            </dt>
            <dd>
                <span class="metric-val">{{ fixed(paraxial.bfl, 3) }}</span>
                <small class="metric-sub"
                    >{{ tr('fragments.mmZImageLight') }}
                    {{ paraxial.image_direction < 0 ? '← −z' : '→ +z' }}</small
                >
            </dd>
        </div>
        <div>
            <dt :title="tr('metrics.wfnTip')">{{ tr('metrics.wfn') }}</dt>
            <dd>
                <span class="metric-val">ƒ / {{ fixed(paraxial.f_number, 2) }}</span>
            </dd>
        </div>
        <div>
            <dt>{{ tr('metrics.imageNa') }}</dt>
            <dd>
                <span class="metric-val">{{ fixed(paraxial.image_na, 3) }}</span>
            </dd>
        </div>
        <div>
            <dt>{{ tr('metrics.objectNa') }}</dt>
            <dd>
                <span class="metric-val">{{ fixed(paraxial.object_na, 3) }}</span>
                <small class="metric-sub"
                    >{{ tr('fragments.n').trim() }} {{ fixed(paraxial.object_index, 4) }})</small
                >
            </dd>
        </div>
        <div>
            <dt>{{ tr('metrics.ffd') }}</dt>
            <dd>
                <span class="metric-val">{{ fixed(paraxial.front_focal_distance, 3) }}</span>
                <small>mm</small>
            </dd>
        </div>
        <div>
            <dt :title="tr('metrics.petzvalTip')">{{ tr('metrics.petzval') }}</dt>
            <dd>
                <span class="metric-val">{{ petzvalSum }}</span>
                <small>mm⁻¹</small>
            </dd>
        </div>
        <div>
            <dt>{{ tr('metrics.rmsSpot') }}</dt>
            <dd>
                <span class="metric-val">{{ rmsSpot }}</span>
            </dd>
        </div>
    </dl>
</template>
