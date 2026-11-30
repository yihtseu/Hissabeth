<script setup lang="ts">
import { computed } from 'vue';
import { useSiteI18n } from '../i18n';
import ReleasePanel from './ReleasePanel.vue';

const { t } = useSiteI18n();
const platforms = computed(() => [
    {
        name: t('downloadPlatformWindows'),
        arch: 'x64',
        assets: ['.msi'],
    },
    {
        name: 'macOS',
        arch: t('downloadArchArm'),
        assets: ['.dmg'],
    },
    {
        name: t('downloadPlatformLinux'),
        arch: 'x64',
        assets: ['AppImage', '.deb'],
    },
]);
</script>

<template>
    <div class="download">
        <div class="tw:mx-auto tw:max-w-[90rem] tw:pt-0">
            <h1 class="tw:mt-0">{{ t('downloadTitle') }}</h1>
            <div class="tw:mt-8">
                <ReleasePanel />
            </div>

            <h2>{{ t('downloadPlatformsTitle') }}</h2>
            <p>{{ t('downloadPlatformsBody') }}</p>
            <table>
                <thead>
                    <tr>
                        <th>{{ t('downloadPlatformCol') }}</th>
                        <th>{{ t('downloadArchitectureCol') }}</th>
                        <th>{{ t('downloadAssetsCol') }}</th>
                    </tr>
                </thead>
                <tbody>
                    <tr v-for="platform in platforms" :key="`${platform.name}-${platform.arch}`">
                        <td>{{ platform.name }}</td>
                        <td>{{ platform.arch }}</td>
                        <td>
                            <span class="tw:inline-flex tw:flex-wrap tw:gap-1.5">
                                <code v-for="asset in platform.assets" :key="asset">{{
                                    asset
                                }}</code>
                            </span>
                        </td>
                    </tr>
                </tbody>
            </table>

            <section class="tw:mt-10 tw:grid tw:gap-8">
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
