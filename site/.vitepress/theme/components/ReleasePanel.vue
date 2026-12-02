<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { VPButton } from 'vitepress/theme';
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
            <div class="release-groups">
                <section v-for="group in groups" :key="`${group.os}-${group.arch}`">
                    <h3 class="release-group-title">
                        {{ groupOsLabel(group.os) }} · {{ archLabel(group.arch) }}
                    </h3>
                    <div class="release-cards">
                        <div
                            v-for="asset in group.assets"
                            :key="asset.url"
                            class="release-card"
                            :class="{ recommended: isRecommended(asset) }"
                        >
                            <div class="release-card-head">
                                <span>{{ t(KIND_META[asset.kind].short) }}</span>
                                <span v-if="isRecommended(asset)" class="release-badge">
                                    {{ t('downloadRecommended') }}
                                </span>
                            </div>
                            <span class="release-card-file">{{ asset.name }}</span>
                            <div class="release-card-foot">
                                <span class="size">{{ megabytes(asset.size) }}</span>
                                <VPButton
                                    theme="alt"
                                    size="medium"
                                    tag="a"
                                    :href="asset.url"
                                    :text="t('downloadGet')"
                                />
                            </div>
                        </div>
                    </div>
                </section>
            </div>
        </template>

        <p v-else class="release-meta">
            <a :href="RELEASES_URL">{{ t('downloadFallback') }}</a>
        </p>
    </div>
</template>
