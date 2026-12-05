<script setup lang="ts">
import { useSiteI18n } from '../i18n';
import CommandLine from './CommandLine.vue';
import ReleasePanel from './ReleasePanel.vue';

const { t } = useSiteI18n();
</script>

<template>
    <div class="download">
        <div class="tw:mx-auto tw:max-w-[90rem] tw:pt-0">
            <h1 class="tw:mt-0">{{ t('downloadTitle') }}</h1>

            <h2>{{ t('downloadPmTitle') }}</h2>
            <div class="pm-grid">
                <CommandLine platform="Windows" command="winget install yihtseu.Hissabeth" />
                <CommandLine platform="macOS" command="brew install --cask yihtseu/tap/hissabeth" />
                <CommandLine
                    platform="Ubuntu"
                    :command="'sudo add-apt-repository ppa:yihtseu/hissabeth\nsudo apt install hissabeth'"
                />
            </div>

            <h2>{{ t('downloadDirectTitle') }}</h2>
            <div class="tw:mt-6">
                <ReleasePanel />
            </div>

            <h3>{{ t('unsignedTitle') }}</h3>
            <p>{{ t('unsignedBody') }}</p>
            <ul>
                <li>{{ t('unsignedWindows') }}</li>
                <li>{{ t('unsignedMac') }}</li>
                <li>{{ t('unsignedLinux') }}</li>
            </ul>

            <h2>{{ t('downloadWebTitle') }}</h2>
            <div
                class="tw:mt-6 tw:flex tw:flex-col tw:gap-5 tw:rounded-2xl tw:border tw:border-(--vp-c-divider) tw:p-6 tw:sm:flex-row tw:sm:items-center tw:sm:justify-between"
            >
                <div class="tw:min-w-0 tw:text-sm tw:leading-6">
                    <div class="tw:text-(--vp-c-text-1)">{{ t('downloadWebBody') }}</div>
                    <div class="tw:mt-2 tw:text-(--vp-c-text-2)">{{ t('downloadWebLimits') }}</div>
                </div>
                <a
                    class="tw:inline-flex tw:shrink-0 tw:items-center tw:justify-center tw:rounded-full tw:border tw:border-(--vp-c-divider) tw:px-5 tw:py-2 tw:text-sm tw:font-semibold tw:text-(--vp-c-text-1) tw:no-underline tw:transition-colors tw:hover:border-(--vp-c-brand-1) tw:hover:text-(--vp-c-brand-1)"
                    href="https://bench.hissabeth.org/"
                >
                    {{ t('downloadWebShort') }}
                </a>
            </div>
        </div>
    </div>
</template>
