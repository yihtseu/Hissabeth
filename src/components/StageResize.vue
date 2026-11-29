<script setup lang="ts">
import { tr } from '../i18n';

/** The grip under a drawing stage that drags its height; the parent owns the height and handlers. */
defineProps<{ height: number }>();
</script>

<template>
    <div
        class="stage-resize tw:relative tw:h-2 tw:cursor-ns-resize tw:touch-none tw:after:absolute tw:after:top-0.5 tw:after:left-1/2 tw:after:-ml-[22px] tw:after:h-1 tw:after:w-11 tw:after:rounded-xs tw:after:bg-(--border-strong) tw:hover:after:bg-accent tw:focus-visible:after:bg-accent"
        role="separator"
        aria-orientation="horizontal"
        tabindex="0"
        :aria-label="tr('optical.stageResize')"
        :title="tr('optical.stageResize')"
        :aria-valuenow="height"
    ></div>
</template>
