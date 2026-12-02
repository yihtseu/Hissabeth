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

            <section class="tw:mt-10 tw:grid tw:gap-8">
                <div>
                    <h2 class="tw:mt-0 tw:border-t-0 tw:pt-0">{{ t('downloadGuideTitle') }}</h2>
                    <ul>
                        <li>{{ t('downloadGuideWindows') }}</li>
                        <li>{{ t('downloadGuideMac') }}</li>
                        <li>{{ t('downloadGuideLinux') }}</li>
                    </ul>
                </div>
                <div>
                    <h2 class="tw:mt-0 tw:border-t-0 tw:pt-0">{{ t('unsignedTitle') }}</h2>
                    <p>{{ t('unsignedBody') }}</p>
                    <ul>
                        <li>{{ t('unsignedWindows') }}</li>
                        <li>{{ t('unsignedMac') }}</li>
                        <li>{{ t('unsignedLinux') }}</li>
                    </ul>
                </div>
                <div>
                    <h2 class="tw:mt-0 tw:border-t-0 tw:pt-0">{{ t('downloadBoxTitle') }}</h2>
                    <ul>
                        <li>{{ t('downloadBoxApp') }}</li>
                        <li>{{ t('downloadBoxEngine') }}</li>
                        <li>{{ t('downloadBoxAgent') }}</li>
                    </ul>
                    <p>{{ t('downloadBoxAgents') }}</p>
                </div>
            </section>
        </div>
    </div>
</template>
