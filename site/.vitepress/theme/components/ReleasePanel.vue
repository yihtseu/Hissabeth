<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { format, useSiteI18n, type Key } from '../i18n';

const REPO = 'yihtseu/Hissabeth';
const RELEASES_URL = `https://github.com/${REPO}/releases`;

type Os = 'windows' | 'mac' | 'linux';
type Kind = 'exe' | 'msi' | 'dmgArm' | 'dmgIntel' | 'appImage' | 'deb' | 'rpm';
type Arch = 'x64' | 'arm64' | 'intel';

interface Asset {
    kind: Kind;
    name: string;
    url: string;
    size: number;
}

interface Group {
    os: Os;
    arch: Arch;
    assets: Asset[];
}

type ReleaseState =
    | { state: 'loading' }
    | { state: 'none' }
    | { state: 'error' }
    | { state: 'ready'; version: string; date: string; assets: Asset[] };

const KIND_ORDER: Kind[] = ['exe', 'msi', 'dmgArm', 'dmgIntel', 'appImage', 'deb', 'rpm'];

const KIND_META: Record<Kind, { pattern: RegExp; os: Os; arch: Arch; label: Key; short: Key }> = {
    exe: {
        pattern: /setup\.exe$/i,
        os: 'windows',
        arch: 'x64',
        label: 'assetExe',
        short: 'assetExeShort',
    },
    msi: {
        pattern: /\.msi$/i,
        os: 'windows',
        arch: 'x64',
        label: 'assetMsi',
        short: 'assetMsiShort',
    },
    dmgArm: {
        pattern: /(aarch64|arm64)\.dmg$/i,
        os: 'mac',
        arch: 'arm64',
        label: 'assetDmgArm',
        short: 'assetDmgShort',
    },
    dmgIntel: {
        pattern: /(x64|x86_64)\.dmg$/i,
        os: 'mac',
        arch: 'intel',
        label: 'assetDmgIntel',
        short: 'assetDmgIntelShort',
    },
    appImage: {
        pattern: /\.AppImage$/,
        os: 'linux',
        arch: 'x64',
        label: 'assetAppImage',
        short: 'assetAppImageShort',
    },
    deb: {
        pattern: /\.deb$/i,
        os: 'linux',
        arch: 'x64',
        label: 'assetDeb',
        short: 'assetDebShort',
    },
    rpm: {
        pattern: /\.rpm$/i,
        os: 'linux',
        arch: 'x64',
        label: 'assetRpm',
        short: 'assetRpmShort',
    },
};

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
        if (asset) return { asset, label: KIND_META[kind].label };
    }
    return null;
});

function isRecommended(asset: Asset): boolean {
    return primary.value?.asset.url === asset.url;
}

const osLabel = computed(() => {
    if (os.value === 'windows') return t('osWindows');
    if (os.value === 'mac') return t('osMac');
    if (os.value === 'linux') return t('osLinux');
    return '';
});

function groupOsLabel(groupOs: Os): string {
    if (groupOs === 'windows') return t('osWindows');
    if (groupOs === 'mac') return t('osMac');
    return t('osLinux');
}

function archLabel(arch: Arch): string {
    if (arch === 'arm64') return t('downloadArchArm');
    if (arch === 'intel') return t('downloadArchIntel');
    return 'x64';
}

const released = computed(() =>
    ready.value
        ? new Intl.DateTimeFormat(locale.value, { dateStyle: 'long' }).format(
              new Date(ready.value.date),
          )
        : '',
);

const groups = computed<Group[]>(() => {
    if (!ready.value) return [];
    const byKey = new Map<string, Group>();
    for (const kind of KIND_ORDER) {
        const meta = KIND_META[kind];
        for (const asset of ready.value.assets) {
            if (asset.kind !== kind) continue;
            const key = `${meta.os}-${meta.arch}`;
            let group = byKey.get(key);
            if (!group) {
                group = { os: meta.os, arch: meta.arch, assets: [] };
                byKey.set(key, group);
            }
            group.assets.push(asset);
        }
    }
    const osOrder: Os[] = ['windows', 'mac', 'linux'];
    return [...byKey.values()].toSorted((a, b) => osOrder.indexOf(a.os) - osOrder.indexOf(b.os));
});

const primaryText = computed(() => format(t('downloadFor'), { os: osLabel.value }));

const primaryTitle = computed(() => {
    const kind = primary.value?.asset.kind;
    if (!kind) return '';
    const meta = KIND_META[kind];
    return `${groupOsLabel(meta.os)} · ${archLabel(meta.arch)}`;
});

const versionText = computed(() =>
    ready.value
        ? format(t('downloadVersion'), { version: ready.value.version, date: released.value })
        : '',
);

const rows = computed(() =>
    groups.value.flatMap((group) =>
        group.assets.map((asset) => ({ os: group.os, arch: group.arch, asset })),
    ),
);

// `.vp-doc a` underlines and colours every link; the buttons opt out.
const muted = 'tw:mt-4 tw:text-sm tw:text-(--vp-c-text-2)';
const hero =
    'tw:flex tw:flex-col tw:gap-5 tw:rounded-2xl tw:border tw:border-(--vp-c-divider) tw:bg-(--vp-c-bg-soft) tw:p-6 tw:sm:flex-row tw:sm:items-center tw:sm:justify-between';
const table =
    'tw:divide-y tw:divide-(--vp-c-divider) tw:overflow-hidden tw:rounded-xl tw:border tw:border-(--vp-c-divider)';
const brandButton =
    'tw:inline-flex tw:shrink-0 tw:items-center tw:justify-center tw:rounded-full tw:bg-(--vp-button-brand-bg) tw:px-6 tw:py-2.5 tw:text-[15px] tw:font-semibold tw:text-(--vp-button-brand-text) tw:no-underline tw:transition-colors tw:hover:bg-(--vp-button-brand-hover-bg) tw:hover:text-(--vp-button-brand-text)';
const altButton =
    'tw:shrink-0 tw:rounded-full tw:border tw:border-(--vp-c-divider) tw:px-4 tw:py-1 tw:text-sm tw:font-medium tw:text-(--vp-c-text-1) tw:no-underline tw:transition-colors tw:hover:border-(--vp-c-brand-1) tw:hover:text-(--vp-c-brand-1)';
const badge =
    'tw:rounded-full tw:bg-(--vp-c-brand-soft) tw:px-2 tw:py-px tw:text-xs tw:font-medium tw:text-(--vp-c-brand-1)';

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
                assets: { name: string; browser_download_url: string; size: number }[];
            } = await response.json();
            const assets: Asset[] = [];
            for (const asset of data.assets) {
                const kind = KIND_ORDER.find((name) => KIND_META[name].pattern.test(asset.name));
                if (kind)
                    assets.push({
                        kind,
                        name: asset.name,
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
        <div v-if="release.state === 'loading'" :class="muted">
            {{ t('downloadLoading') }}
        </div>

        <template v-else-if="ready">
            <div :class="hero">
                <div class="tw:min-w-0">
                    <div class="tw:text-lg tw:font-semibold tw:text-(--vp-c-text-1)">
                        {{ primary ? primaryTitle : t('downloadMobileTitle') }}
                    </div>
                    <div class="tw:mt-1 tw:text-sm tw:text-(--vp-c-text-2)">
                        <template v-if="primary">
                            {{ t(KIND_META[primary.asset.kind].short) }} ·
                            {{ megabytes(primary.asset.size) }}
                        </template>
                        <template v-else>{{ t('downloadMobileBody') }}</template>
                    </div>
                    <div class="tw:mt-1 tw:text-sm tw:text-(--vp-c-text-3)">{{ versionText }}</div>
                </div>
                <a v-if="primary" :class="brandButton" :href="primary.asset.url">
                    {{ primaryText }}
                </a>
                <a v-else :class="brandButton" href="https://bench.hissabeth.org/">
                    {{ t('downloadWebShort') }}
                </a>
            </div>

            <div class="tw:mt-8 tw:mb-3 tw:text-sm tw:font-semibold tw:text-(--vp-c-text-2)">
                {{ t('downloadAllFiles') }}
            </div>
            <div :class="table">
                <div
                    v-for="row in rows"
                    :key="row.asset.url"
                    class="tw:flex tw:flex-wrap tw:items-center tw:gap-x-4 tw:gap-y-1 tw:px-4 tw:py-3 tw:sm:flex-nowrap"
                >
                    <div class="tw:w-full tw:text-sm tw:font-semibold tw:sm:w-52 tw:sm:shrink-0">
                        {{ groupOsLabel(row.os) }}
                        <span class="tw:font-normal tw:text-(--vp-c-text-2)">
                            {{ archLabel(row.arch) }}
                        </span>
                    </div>
                    <div class="tw:min-w-0 tw:flex-1">
                        <div class="tw:flex tw:items-center tw:gap-2 tw:text-sm">
                            {{ t(KIND_META[row.asset.kind].short) }}
                            <span v-if="isRecommended(row.asset)" :class="badge">
                                {{ t('downloadRecommended') }}
                            </span>
                        </div>
                        <div
                            class="tw:truncate tw:font-mono tw:text-xs tw:text-(--vp-c-text-3)"
                            :title="row.asset.name"
                        >
                            {{ row.asset.name }}
                        </div>
                    </div>
                    <div
                        class="tw:w-16 tw:text-right tw:text-sm tw:text-(--vp-c-text-2) tw:tabular-nums"
                    >
                        {{ megabytes(row.asset.size) }}
                    </div>
                    <a :class="altButton" :href="row.asset.url">{{ t('downloadGet') }}</a>
                </div>
            </div>
        </template>

        <div v-else :class="muted">
            <a :href="RELEASES_URL">{{ t('downloadFallback') }}</a>
        </div>
    </div>
</template>
