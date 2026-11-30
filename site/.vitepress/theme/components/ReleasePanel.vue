<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { VPButton } from 'vitepress/theme';
import { format, useSiteI18n, type Key } from '../i18n';

const REPO = 'yihtseu/Hissabeth';
const RELEASES_URL = `https://github.com/${REPO}/releases`;

type Os = 'windows' | 'mac' | 'linux';
type Kind = 'exe' | 'msi' | 'dmgArm' | 'dmgIntel' | 'appImage' | 'deb' | 'rpm';

interface Asset {
    kind: Kind;
    url: string;
    size: number;
}

type ReleaseState =
    | { state: 'loading' }
    | { state: 'none' }
    | { state: 'error' }
    | { state: 'ready'; version: string; date: string; assets: Asset[] };

const KINDS: [Kind, RegExp, Key, Os][] = [
    ['exe', /setup\.exe$/i, 'assetExe', 'windows'],
    ['msi', /\.msi$/i, 'assetMsi', 'windows'],
    ['dmgArm', /(aarch64|arm64)\.dmg$/i, 'assetDmgArm', 'mac'],
    ['dmgIntel', /(x64|x86_64)\.dmg$/i, 'assetDmgIntel', 'mac'],
    ['appImage', /\.AppImage$/, 'assetAppImage', 'linux'],
    ['deb', /\.deb$/i, 'assetDeb', 'linux'],
    ['rpm', /\.rpm$/i, 'assetRpm', 'linux'],
];

const { locale, t } = useSiteI18n();

const release = ref<ReleaseState>({ state: 'loading' });
const ready = computed(() => (release.value.state === 'ready' ? release.value : null));
const os = ref<Os | null>(null);
const macIntel = ref(false);

function detectOs(): Os | null {
    const platform =
        (navigator as Navigator & { userAgentData?: { platform: string } }).userAgentData
            ?.platform ?? navigator.userAgent;
    if (/android|iphone|ipad/i.test(navigator.userAgent)) return null;
    if (/win/i.test(platform)) return 'windows';
    if (/mac/i.test(platform)) return 'mac';
    if (/linux|x11/i.test(platform)) return 'linux';
    return null;
}

function megabytes(bytes: number): string {
    return `${(bytes / 1024 / 1024).toFixed(0)} MB`;
}

const primary = computed(() => {
    if (!ready.value || !os.value) return null;
    const preferred: Record<Os, Kind[]> = {
        windows: ['exe', 'msi'],
        mac: macIntel.value ? ['dmgIntel', 'dmgArm'] : ['dmgArm', 'dmgIntel'],
        linux: ['appImage', 'deb'],
    };
    for (const kind of preferred[os.value]) {
        const asset = ready.value.assets.find((candidate) => candidate.kind === kind);
        if (asset) return { asset, label: KINDS.find(([name]) => name === kind)![2] };
    }
    return null;
});

const osLabel = computed(() => {
    if (os.value === 'windows') return t('osWindows');
    if (os.value === 'mac') return t('osMac');
    if (os.value === 'linux') return t('osLinux');
    return '';
});

const released = computed(() =>
    ready.value
        ? new Intl.DateTimeFormat(locale.value, { dateStyle: 'long' }).format(
              new Date(ready.value.date),
          )
        : '',
);

function assetsOf(kind: Kind): Asset[] {
    return ready.value?.assets.filter((asset) => asset.kind === kind) ?? [];
}

const primaryText = computed(() => format(t('downloadFor'), { os: osLabel.value }));

onMounted(() => {
    os.value = detectOs();
    const userAgentData = (
        navigator as Navigator & {
            userAgentData?: {
                getHighEntropyValues(hints: string[]): Promise<{ architecture?: string }>;
            };
        }
    ).userAgentData;
    if (os.value === 'mac' && userAgentData) {
        userAgentData
            .getHighEntropyValues(['architecture'])
            .then(({ architecture }) => {
                macIntel.value = architecture === 'x86';
            })
            .catch(() => {});
    }
    void loadRelease();
});

async function loadRelease(): Promise<void> {
    try {
        const response = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
            headers: { Accept: 'application/vnd.github+json' },
        });
        if (response.status === 404) {
            release.value = { state: 'none' };
        } else if (!response.ok) {
            release.value = { state: 'error' };
        } else {
            const data: {
                tag_name: string;
                published_at: string;
                html_url: string;
                assets: { name: string; browser_download_url: string; size: number }[];
            } = await response.json();
            const assets: Asset[] = [];
            for (const asset of data.assets) {
                const match = KINDS.find(([, pattern]) => pattern.test(asset.name));
                if (match)
                    assets.push({
                        kind: match[0],
                        url: asset.browser_download_url,
                        size: asset.size,
                    });
            }
            release.value = {
                state: 'ready',
                version: data.tag_name.replace(/^v/, ''),
                date: data.published_at,
                assets,
            };
        }
    } catch {
        release.value = { state: 'error' };
    }
}
</script>

<template>
    <div aria-live="polite">
        <p v-if="release.state === 'loading'" class="release-meta">
            {{ t('downloadLoading') }}
        </p>

        <template v-else-if="ready">
            <div v-if="primary" class="tw:flex tw:flex-col tw:items-start tw:gap-2">
                <VPButton
                    theme="brand"
                    size="big"
                    tag="a"
                    :href="primary.asset.url"
                    :text="primaryText"
                />
                <span class="release-file">{{ t(primary.label) }}</span>
            </div>
            <p class="release-meta">
                {{
                    format(t('downloadVersion'), {
                        version: ready.version,
                        date: released,
                    })
                }}
            </p>
            <h3>{{ t('downloadOther') }}</h3>
            <div class="release-list">
                <template v-for="[kind, , label] in KINDS" :key="kind">
                    <a
                        v-for="asset in assetsOf(kind)"
                        :key="asset.url"
                        :href="asset.url"
                        class="release-row"
                    >
                        <span>{{ t(label) }}</span>
                        <span class="size">{{ megabytes(asset.size) }}</span>
                    </a>
                </template>
            </div>
        </template>

        <div v-else>
            <VPButton
                theme="brand"
                size="big"
                tag="a"
                :href="RELEASES_URL"
                :text="t('downloadFallback')"
            />
        </div>
    </div>
</template>
