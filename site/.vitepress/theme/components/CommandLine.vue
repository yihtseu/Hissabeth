<script setup lang="ts">
import { ref } from 'vue';
import { useSiteI18n } from '../i18n';

const props = defineProps<{ platform: string; command: string }>();
const { t } = useSiteI18n();

const copied = ref(false);
let timer: ReturnType<typeof setTimeout> | undefined;

async function copy(): Promise<void> {
    try {
        await navigator.clipboard.writeText(props.command);
    } catch {
        const area = document.createElement('textarea');
        area.value = props.command;
        document.body.appendChild(area);
        area.select();
        document.execCommand('copy');
        area.remove();
    }
    copied.value = true;
    clearTimeout(timer);
    timer = setTimeout(() => (copied.value = false), 1600);
}
</script>

<template>
    <div class="command-line">
        <span class="command-platform">{{ platform }}</span>
        <code class="command-text">{{ command }}</code>
        <button class="command-copy" type="button" @click="copy">
            {{ copied ? t('copiedCommand') : t('copyCommand') }}
        </button>
    </div>
</template>
