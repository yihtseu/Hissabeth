<script setup lang="ts">
import { tr } from '../i18n';
import NumberField from './NumberField.vue';
import NumberListField from './NumberListField.vue';
import type { EndpointSurface } from '../types';

const props = defineProps<{
    /** "Object" or "Image"; prefixes every accessible label. */
    name: 'Object' | 'Image';
    modelValue: EndpointSurface;
    /** Concise statement of where this profile sits and what it requires. */
    note: string;
    /** Problem with the current draft values, shown beside the controls. */
    problem?: string;
}>();
const emit = defineEmits<{ 'update:modelValue': [value: EndpointSurface] }>();

const patch = (p: Partial<EndpointSurface>): void =>
    emit('update:modelValue', { ...props.modelValue, ...p });
const surface = (): string =>
    tr(props.name === 'Object' ? 'sys.objectSurface' : 'sys.imageSurface');
const label = (key: string): string => tr(`sys.endpointAria.${key}`, { surface: surface() });
</script>

<template>
    <details class="subpanel endpoint">
        <summary>
            <h4>{{ surface() }}</h4>
        </summary>
        <div class="form-grid">
            <div class="field">
                <label :for="`ep-${name}-radius`">{{ tr('sys.endpointRadius') }}</label>
                <NumberField
                    :id="`ep-${name}-radius`"
                    :aria-label="label('radius')"
                    :model-value="modelValue.radius"
                    @update:model-value="(v: number) => patch({ radius: v })"
                />
            </div>
            <div class="field">
                <label :for="`ep-${name}-conic`">{{ tr('sys.endpointConic') }}</label>
                <NumberField
                    :id="`ep-${name}-conic`"
                    :aria-label="label('conic')"
                    :model-value="modelValue.conic"
                    @update:model-value="(v: number) => patch({ conic: v })"
                />
            </div>
            <div class="field">
                <label :for="`ep-${name}-aperture`">{{ tr('sys.endpointClear') }}</label>
                <NumberField
                    :id="`ep-${name}-aperture`"
                    min="0"
                    :aria-label="label('clear')"
                    :model-value="modelValue.aperture"
                    @update:model-value="(v: number) => patch({ aperture: v })"
                />
                <small>{{ tr('sys.endpointPositive') }}</small>
            </div>
            <div class="field">
                <label class="inline"
                    ><input
                        type="checkbox"
                        :aria-label="label('clip')"
                        :checked="modelValue.clear_aperture"
                        @change="
                            patch({ clear_aperture: ($event.target as HTMLInputElement).checked })
                        "
                    />
                    {{ tr('sys.endpointClip') }}</label
                >
            </div>
            <div class="field">
                <label :for="`ep-${name}-draw`">{{ tr('sys.endpointDraw') }}</label>
                <NumberField
                    :id="`ep-${name}-draw`"
                    readonly
                    :aria-label="label('draw')"
                    :model-value="modelValue.semi_diameter"
                />
            </div>
            <div class="field">
                <label :for="`ep-${name}-even`">{{ tr('sys.endpointEven') }}</label>
                <NumberListField
                    :id="`ep-${name}-even`"
                    allow-empty
                    :aria-label="label('even')"
                    :model-value="modelValue.even"
                    @update:model-value="(v: number[]) => patch({ even: v })"
                />
            </div>
            <div class="field">
                <label :for="`ep-${name}-odd`">{{ tr('sys.endpointOdd') }}</label>
                <NumberListField
                    :id="`ep-${name}-odd`"
                    allow-empty
                    :aria-label="label('odd')"
                    :model-value="modelValue.odd"
                    @update:model-value="(v: number[]) => patch({ odd: v })"
                />
            </div>
        </div>
        <small class="hint">{{ note }}</small>
        <small v-if="problem" class="warn-text" role="alert">{{ problem }}</small>
    </details>
</template>
