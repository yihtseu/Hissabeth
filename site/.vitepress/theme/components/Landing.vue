<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { withBase } from 'vitepress';
import { useSiteI18n } from '../i18n';
import { initTrace } from '../trace';

const { locale, t } = useSiteI18n();

const root = ref<HTMLElement>();
let stopTrace: (() => void) | undefined;

onMounted(() => {
    if (root.value) stopTrace = initTrace(root.value);
});
onBeforeUnmount(() => stopTrace?.());

const shots = {
    layout: 'layout',
    spot: 'spot',
    bench: 'bench-3d',
} as const;

const downloadLink = computed(() =>
    withBase(locale.value === 'zh-CN' ? '/zh/download' : '/en/download'),
);

function shot(name: keyof typeof shots): string {
    return withBase(`/screenshots/${shots[name]}-${locale.value}.png`);
}
</script>

<template>
    <div ref="root" class="landing">
        <section class="tw:mx-auto tw:max-w-[90rem] tw:pt-0">
            <h1
                class="tw:mt-0 tw:max-w-[18em] tw:whitespace-pre-line tw:text-[clamp(2.6rem,6vw,4rem)] tw:leading-[1.05] tw:tracking-[-0.02em]"
            >
                {{ t('heroTitle') }}
            </h1>
            <div class="tw:mt-8 tw:flex tw:flex-wrap tw:gap-3">
                <a
                    :href="downloadLink"
                    class="tw:inline-flex tw:items-center tw:justify-center tw:rounded-full tw:px-6 tw:py-2.5 tw:text-[15px] tw:font-semibold tw:no-underline tw:transition-colors tw:bg-(--vp-button-brand-bg) tw:text-(--vp-button-brand-text) tw:hover:bg-(--vp-button-brand-hover-bg) tw:hover:text-(--vp-button-brand-text)"
                >
                    {{ t('ctaDownload') }}
                </a>
                <a
                    href="https://bench.hissabeth.org/"
                    class="tw:inline-flex tw:items-center tw:justify-center tw:rounded-full tw:px-6 tw:py-2.5 tw:text-[15px] tw:font-semibold tw:no-underline tw:transition-colors tw:border tw:border-(--vp-c-divider) tw:text-(--vp-c-text-1) tw:hover:border-(--vp-c-brand-1) tw:hover:text-(--vp-c-brand-1)"
                >
                    {{ t('ctaWeb') }}
                </a>
            </div>
            <figure class="tw:mt-8">
                <div class="trace-frame">
                    <svg
                        id="trace"
                        role="img"
                        aria-labelledby="trace-caption"
                        class="tw:block tw:h-auto tw:w-full tw:cursor-ew-resize tw:touch-pan-y tw:select-none"
                    ></svg>
                </div>
                <figcaption
                    class="trace-caption tw:mt-4 tw:grid tw:gap-x-10 tw:gap-y-4 tw:text-sm tw:lg:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)]"
                >
                    <p id="trace-caption" class="tw:max-w-[64ch]">
                        {{ t('traceCaption') }}
                    </p>
                    <div class="tw:flex tw:flex-wrap tw:items-center tw:gap-x-6 tw:gap-y-3">
                        <label class="tw:flex tw:items-center tw:gap-3">
                            <span>{{ t('traceField') }}</span>
                            <input
                                id="field"
                                type="range"
                                min="0"
                                max="14"
                                step="0.1"
                                value="10"
                                class="trace-field tw:w-36"
                            />
                            <output id="field-value" for="field" class="tw:w-12">10.0°</output>
                        </label>
                        <span class="tw:flex tw:gap-2">
                            <span>{{ t('traceImage') }}</span>
                            <output id="image-height">17.6 mm</output>
                        </span>
                        <span id="legend" class="tw:flex tw:gap-3"></span>
                    </div>
                </figcaption>
            </figure>
        </section>

        <section
            id="features"
            class="tw:mx-auto tw:mt-28 tw:flex tw:max-w-[90rem] tw:scroll-mt-8 tw:flex-col tw:gap-24 tw:sm:mt-36 tw:sm:gap-32"
        >
            <article class="tw:grid tw:gap-6">
                <div>
                    <h2 class="tw:mt-0 tw:border-t-0 tw:pt-0">
                        {{ t('featureLayoutTitle') }}
                    </h2>
                    <p class="tw:max-w-[56ch]">{{ t('featureLayoutBody') }}</p>
                </div>
                <img
                    :src="shot('layout')"
                    :alt="t('featureLayoutTitle')"
                    width="1440"
                    height="900"
                    class="tw:w-full"
                />
            </article>

            <article class="tw:grid tw:gap-6">
                <div>
                    <h2 class="tw:mt-0 tw:border-t-0 tw:pt-0">
                        {{ t('featureSpotTitle') }}
                    </h2>
                    <p class="tw:max-w-[56ch]">{{ t('featureSpotBody') }}</p>
                </div>
                <img
                    :src="shot('spot')"
                    :alt="t('featureSpotTitle')"
                    width="1440"
                    height="900"
                    class="tw:w-full"
                />
            </article>

            <article class="tw:grid tw:gap-6">
                <div>
                    <h2 class="tw:mt-0 tw:border-t-0 tw:pt-0">
                        {{ t('featureBenchTitle') }}
                    </h2>
                    <p class="tw:max-w-[56ch]">{{ t('featureBenchBody') }}</p>
                    <h2 class="tw:mt-12 tw:border-t-0 tw:pt-0">
                        {{ t('featureOptimizeTitle') }}
                    </h2>
                    <p class="tw:max-w-[56ch]">{{ t('featureOptimizeBody') }}</p>
                </div>
                <img
                    :src="shot('bench')"
                    :alt="t('featureBenchTitle')"
                    width="1440"
                    height="900"
                    class="tw:w-full"
                />
            </article>
        </section>
    </div>
</template>
