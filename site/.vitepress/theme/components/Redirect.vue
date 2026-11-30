<script setup lang="ts">
import { onMounted } from 'vue';
import { withBase } from 'vitepress';

onMounted(() => {
    const languages = navigator.languages ?? [navigator.language];
    const chinese = languages.some((language) => language.toLowerCase().startsWith('zh'));
    location.replace(withBase(chinese ? '/zh/' : '/en/'));
});
</script>

<template>
    <div
        class="tw:flex tw:min-h-screen tw:items-center tw:justify-center tw:bg-[var(--vp-c-bg)] tw:text-[var(--vp-c-text-1)]"
    >
        <p>
            <a :href="withBase('/en/')" class="tw:underline">English</a>
            <span class="tw:mx-2 tw:text-[var(--vp-c-text-2)]">·</span>
            <a :href="withBase('/zh/')" class="tw:underline">中文</a>
        </p>
    </div>
</template>
