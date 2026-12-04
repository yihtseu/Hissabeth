<script setup lang="ts">
export type VerdictTone = 'ok' | 'warn' | 'bad' | 'info';

withDefaults(
    defineProps<{
        tone?: VerdictTone;
        summary: string;
        detail?: string;
    }>(),
    { tone: 'info', detail: '' },
);
</script>

<template>
    <div class="verdict-banner" :class="`tone-${tone}`" role="status">
        <span class="verdict-dot" aria-hidden="true"></span>
        <div class="verdict-copy">
            <span class="verdict-summary">{{ summary }}</span>
            <span v-if="detail" class="verdict-detail">{{ detail }}</span>
        </div>
    </div>
</template>

<style scoped>
.verdict-banner {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px 16px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--panel);
    color: var(--text);
    font-size: 13px;
    line-height: 1.5;
}
.verdict-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    margin-top: 6px;
    flex: 0 0 auto;
    background: var(--accent);
}
.verdict-copy {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
}
.verdict-summary {
    font-weight: 500;
    font-variant-numeric: tabular-nums;
}
.verdict-detail {
    color: var(--muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
}
.tone-ok .verdict-dot {
    background: var(--positive);
}
.tone-warn {
    background: var(--warning-bg);
    border-color: color-mix(in srgb, var(--warning) 35%, var(--border));
}
.tone-warn .verdict-dot {
    background: var(--warning);
}
.tone-bad {
    background: var(--danger-bg);
    border-color: color-mix(in srgb, var(--danger) 40%, var(--border));
}
.tone-bad .verdict-dot {
    background: var(--danger);
}
</style>
