<script setup lang="ts">
import { nextTick, useTemplateRef } from 'vue';
import { tr } from '../i18n';

/**
 * The three analysis views share one sub-navigation; the labels are the existing tab route keys.
 * It is a toolbar of shortcuts into the main view tabs, not a second tab list, so screen readers
 * hear one set of view tabs; aria-current marks the view on screen.
 */
export type AnalysisView = 'Spot diagram' | 'MTF' | 'Analysis';
const props = defineProps<{ active: AnalysisView }>();
const emit = defineEmits<{ navigate: [view: AnalysisView] }>();

const VIEWS: AnalysisView[] = ['Spot diagram', 'MTF', 'Analysis'];

function onKey(e: KeyboardEvent, index: number): void {
    const step =
        e.key === 'ArrowRight' || e.key === 'ArrowDown'
            ? 1
            : e.key === 'ArrowLeft' || e.key === 'ArrowUp'
              ? -1
              : 0;
    const target =
        e.key === 'Home'
            ? 0
            : e.key === 'End'
              ? VIEWS.length - 1
              : step
                ? (index + step + VIEWS.length) % VIEWS.length
                : -1;
    if (target < 0) return;
    e.preventDefault();
    emit('navigate', VIEWS[target]!);
    // Roving tabindex: focus follows the selection so the next arrow key starts from it.
    void nextTick(() => buttons.value?.[target]?.focus());
}
const buttons = useTemplateRef<HTMLButtonElement[]>('buttons');
</script>

<template>
    <div class="analysis-nav" role="toolbar" :aria-label="tr('app.analysisViews')">
        <button
            v-for="(view, i) in VIEWS"
            ref="buttons"
            :key="view"
            type="button"
            class="subnav-pill"
            :aria-current="active === view ? 'page' : undefined"
            :tabindex="active === view ? 0 : -1"
            @click="emit('navigate', view)"
            @keydown="onKey($event, i)"
        >
            {{ tr(`tabs.${view}`) }}
        </button>
    </div>
</template>

<style scoped>
.analysis-nav {
    display: inline-flex;
    gap: 3px;
    padding: 3px;
    margin-bottom: 10px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    width: max-content;
    max-width: 100%;
    overflow-x: auto;
}
.subnav-pill {
    flex: none;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--muted);
    font-size: 12px;
    font-weight: 500;
    padding: 4px 12px;
    min-height: 26px;
    white-space: nowrap;
}
.subnav-pill:hover {
    color: var(--text);
    background: var(--hover);
}
.subnav-pill[aria-current='page'] {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
}
@media (max-width: 480px) {
    .analysis-nav {
        width: 100%;
        justify-content: flex-start;
    }
    .subnav-pill {
        flex: 1 0 auto;
        padding: 4px 10px;
    }
}
</style>
