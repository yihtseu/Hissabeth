<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { ExternalLink, FileUp, Library } from 'lucide-vue-next';
import { useAppearance } from './composables/useAppearance';
import { i18n, tr } from './i18n';
import { errorMessage, inDesktop } from './api';
import { listenEvent } from './platform/events';
import { openExternalUrl, pickBinaryFile } from './platform/files';
import {
    GLASS_FILE_ACCEPT,
    importGlassFiles,
    installGlassFileAs,
    launchedGlassFiles,
    type GlassFileOutcome,
} from './platform/glassImport';
import { closeWebModal } from './platform/modals';
import {
    wasmDismissGlassPrompt,
    wasmGlassCatalogsStatus,
    wasmInstallGlassCatalogBytes,
    wasmRemoveGlassCatalog,
} from './platform/wasmClient';
import type { CatalogWarning } from './types';

/** Mirrors `glass_catalogs::Status` in src-tauri. */
type Origin = { download: { url: string } } | { file: { name: string } };
type InstalledRecord = { origin: Origin; installed_at: number; glasses: number };
type Vendor = {
    catalog: string;
    name: string;
    terms: string | null;
    page: string;
    download: string | null;
    installed: InstalledRecord | null;
    warnings: CatalogWarning[];
    error: string | null;
};
type Status = { prompt: boolean; vendors: Vendor[]; error: string | null };

useAppearance();
const desktop = inDesktop();
const status = ref<Status>();
const loadError = ref('');
const acknowledged = ref(false);
const busy = reactive<Partial<{ [catalog: string]: 'download' | 'import' | 'remove' }>>({});
const failures = reactive<Partial<{ [catalog: string]: string }>>({});
const notes = reactive<Partial<{ [catalog: string]: string }>>({});
const closeError = ref('');

async function refresh(): Promise<void> {
    try {
        status.value = inDesktop()
            ? await invoke<Status>('glass_catalogs')
            : ((await wasmGlassCatalogsStatus()) as Status);
        loadError.value = '';
    } catch (error) {
        loadError.value = errorMessage(error);
    }
}

let stopChanged: UnlistenFn | undefined;
let disposed = false;
onMounted(async () => {
    await refresh();
    try {
        const stop = await listenEvent('glass-catalogs-changed', () => void refresh());
        if (disposed) stop();
        else stopChanged = stop;
    } catch (error) {
        loadError.value = errorMessage(error);
    }
});
onBeforeUnmount(() => {
    disposed = true;
    stopChanged?.();
});

const anyBusy = computed(() => Object.values(busy).some(Boolean));

async function run(
    vendor: Vendor,
    kind: 'download' | 'import' | 'remove',
    action: () => Promise<{ warnings: CatalogWarning[]; glasses: number } | void>,
): Promise<void> {
    busy[vendor.catalog] = kind;
    failures[vendor.catalog] = '';
    notes[vendor.catalog] = '';
    try {
        const done = await action();
        if (done)
            notes[vendor.catalog] = tr('glass.installedNote', {
                n: done.glasses,
                warnings: done.warnings.length,
            });
    } catch (error) {
        failures[vendor.catalog] = errorMessage(error);
    } finally {
        busy[vendor.catalog] = undefined;
        await refresh();
    }
}

type Installed = { record: InstalledRecord; warnings: CatalogWarning[] };
const summary = (r: Installed) => ({ warnings: r.warnings, glasses: r.record.glasses });

function download(vendor: Vendor): Promise<void> {
    return run(vendor, 'download', async () =>
        summary(await invoke<Installed>('glass_catalog_download', { catalog: vendor.catalog })),
    );
}

/** Vendors a single click can fetch: a direct link and nothing usable installed yet. */
const pending = computed(() =>
    (status.value?.vendors ?? []).filter((v) => v.download && (!v.installed || v.error)),
);
const allProgress = ref<{ name: string; index: number; total: number }>();
const allSummary = ref<{ done: number; failed: number }>();

/** One vendor at a time, so each site sees a single request and progress reads in order. */
async function downloadAll(): Promise<void> {
    const queue = pending.value;
    allSummary.value = undefined;
    const failed = await queue.reduce(async (earlier: Promise<number>, vendor, index) => {
        const count = await earlier;
        allProgress.value = { name: vendor.name, index: index + 1, total: queue.length };
        await download(vendor);
        return count + (failures[vendor.catalog] ? 1 : 0);
    }, Promise.resolve(0));
    allProgress.value = undefined;
    allSummary.value = { done: queue.length - failed, failed };
}

function importFile(vendor: Vendor): Promise<void> {
    return run(vendor, 'import', async () => {
        if (!inDesktop()) {
            const picked = await pickBinaryFile('.agf,.AGF,.zip');
            if (!picked) return;
            return wasmInstallGlassCatalogBytes(vendor.catalog, picked.name, picked.bytes);
        }
        const path = await openDialog({
            multiple: false,
            directory: false,
            filters: [{ name: tr('glass.importFilter'), extensions: ['agf', 'AGF', 'zip'] }],
        });
        if (typeof path !== 'string') return;
        return summary(
            await invoke<Installed>('glass_catalog_import', { catalog: vendor.catalog, path }),
        );
    });
}

/** PWA: what became of each file handed in, newest batch first. */
const outcomes = ref<GlassFileOutcome[]>([]);
const importingFiles = ref(false);
const dragging = ref(false);
const filePicker = ref<HTMLInputElement>();
/** Catalog chosen for each unidentified file, by its index in `outcomes`. */
const chosen = reactive<Record<number, string>>({});

async function importFiles(files: readonly File[]): Promise<void> {
    if (!files.length || importingFiles.value) return;
    importingFiles.value = true;
    try {
        outcomes.value = [...(await importGlassFiles(files)), ...outcomes.value];
        for (const key of Object.keys(chosen)) delete chosen[Number(key)];
    } finally {
        importingFiles.value = false;
        await refresh();
    }
}

async function installUnknown(index: number): Promise<void> {
    const outcome = outcomes.value[index];
    const catalog = chosen[index];
    if (outcome?.kind !== 'unknown' || !catalog) return;
    importingFiles.value = true;
    try {
        outcomes.value[index] = await installGlassFileAs(catalog, outcome.file, outcome.bytes);
    } finally {
        importingFiles.value = false;
        await refresh();
    }
}

function dropped(event: DragEvent): void {
    dragging.value = false;
    void importFiles([...(event.dataTransfer?.files ?? [])]);
}

function filesPicked(event: Event): void {
    const input = event.target as HTMLInputElement;
    const files = [...(input.files ?? [])];
    input.value = '';
    void importFiles(files);
}

function vendorName(catalog: string): string {
    return status.value?.vendors.find((v) => v.catalog === catalog)?.name ?? catalog;
}

// Files the OS opened the installed app with arrive here.
watch(
    launchedGlassFiles,
    (files) => {
        if (!files.length || desktop) return;
        launchedGlassFiles.value = [];
        void importFiles(files);
    },
    { immediate: true },
);

function remove(vendor: Vendor): Promise<void> {
    return run(vendor, 'remove', () =>
        inDesktop()
            ? invoke<void>('glass_catalog_remove', { catalog: vendor.catalog })
            : wasmRemoveGlassCatalog(vendor.catalog),
    );
}

async function visit(vendor: Vendor, url: string): Promise<void> {
    failures[vendor.catalog] = '';
    try {
        await openExternalUrl(url);
    } catch (error) {
        failures[vendor.catalog] = tr('glass.openFailed', { url, message: errorMessage(error) });
    }
}

async function close(skip: boolean): Promise<void> {
    closeError.value = '';
    try {
        if (inDesktop()) {
            if (skip) await invoke('glass_catalogs_dismiss');
            await getCurrentWindow().close();
        } else {
            if (skip) await wasmDismissGlassPrompt();
            closeWebModal();
        }
    } catch (error) {
        closeError.value = errorMessage(error);
    }
}

function installedDate(seconds: number): string {
    return new Date(seconds * 1000).toLocaleDateString(i18n.global.locale.value, {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
    });
}

function source(origin: Origin): string {
    if ('file' in origin) return tr('glass.fromFile', { name: origin.file.name });
    try {
        return tr('glass.fromSite', { host: new URL(origin.download.url).host });
    } catch {
        return tr('glass.fromSite', { host: origin.download.url });
    }
}

const link = 'tw:text-accent tw:underline-offset-2 tw:hover:underline';
</script>

<template>
    <div class="settings-app glass-app">
        <header class="settings-heading tw:items-center">
            <Library :size="18" />
            <h1>{{ tr('glass.title') }}</h1>
            <span>{{ tr(desktop ? 'glass.subtitle' : 'glass.webSubtitle') }}</span>
        </header>
        <div v-if="loadError" class="banner error" role="alert">
            {{ tr('glass.loadFailed', { message: loadError })
            }}<button @click="refresh">{{ tr('settings.retry') }}</button>
        </div>
        <div v-if="status?.error" class="banner warn" role="alert">
            {{ tr('glass.manifestFailed', { message: status.error }) }}
        </div>
        <main class="settings-content glass-content">
            <section class="glass-notice" aria-labelledby="glass-notice-title">
                <h2 id="glass-notice-title">{{ tr('glass.noticeTitle') }}</h2>
                <p>{{ tr('glass.noticeOwnership') }}</p>
                <p>{{ tr(desktop ? 'glass.noticeDirect' : 'glass.webNoticeDirect') }}</p>
                <p>{{ tr('glass.noticeTerms') }}</p>
                <label v-if="desktop" class="glass-ack">
                    <input v-model="acknowledged" type="checkbox" />
                    <span>{{ tr('glass.acknowledge') }}</span>
                </label>
            </section>

            <section
                v-if="!desktop"
                class="tw:grid tw:max-w-[720px] tw:gap-2"
                :aria-label="tr('glass.dropTitle')"
            >
                <input
                    ref="filePicker"
                    type="file"
                    multiple
                    :accept="GLASS_FILE_ACCEPT"
                    class="tw:hidden"
                    @change="filesPicked"
                />
                <button
                    type="button"
                    class="tw:flex tw:min-h-28 tw:w-full tw:flex-col tw:items-center tw:justify-center tw:gap-1.5 tw:rounded-app tw:border-2 tw:border-dashed tw:border-border tw:bg-panel tw:p-4 tw:text-center tw:transition-colors tw:hover:border-accent"
                    :class="dragging ? 'tw:border-accent tw:text-accent' : ''"
                    :disabled="importingFiles"
                    @click="filePicker?.click()"
                    @dragenter.prevent="dragging = true"
                    @dragover.prevent="dragging = true"
                    @dragleave.prevent="dragging = false"
                    @drop.prevent="dropped"
                >
                    <FileUp :size="22" aria-hidden="true" />
                    <span class="tw:text-sm tw:font-semibold">{{
                        tr(importingFiles ? 'glass.importingFiles' : 'glass.dropTitle')
                    }}</span>
                    <span class="tw:text-xs tw:text-muted">{{ tr('glass.dropHint') }}</span>
                </button>
                <ol
                    class="tw:m-0 tw:list-decimal tw:pl-5 tw:text-xs tw:leading-relaxed tw:text-muted"
                >
                    <li>{{ tr('glass.webStepOpen') }}</li>
                    <li>{{ tr('glass.webStepDownload') }}</li>
                    <li>{{ tr('glass.webStepReturn') }}</li>
                </ol>
                <ul
                    v-if="outcomes.length"
                    class="tw:m-0 tw:grid tw:list-none tw:gap-1.5 tw:p-0 tw:text-xs"
                    role="status"
                >
                    <li
                        v-for="(outcome, index) in outcomes"
                        :key="index"
                        class="tw:flex tw:flex-wrap tw:items-center tw:gap-2 tw:rounded-app tw:border tw:border-border tw:px-3 tw:py-2"
                    >
                        <code class="tw:break-all">{{ outcome.file }}</code>
                        <span
                            v-if="outcome.kind === 'installed'"
                            class="tw:text-[var(--positive)]"
                            >{{
                                tr('glass.resultInstalled', {
                                    vendor: vendorName(outcome.catalog),
                                    n: outcome.glasses,
                                    warnings: outcome.warnings.length,
                                })
                            }}</span
                        >
                        <span
                            v-else-if="outcome.kind === 'failed'"
                            class="tw:text-danger tw:[overflow-wrap:anywhere]"
                            >{{
                                outcome.catalog
                                    ? tr('glass.resultFailedAs', {
                                          vendor: vendorName(outcome.catalog),
                                          message: outcome.message,
                                      })
                                    : outcome.message
                            }}</span
                        >
                        <template v-else>
                            <span class="tw:text-muted">{{ tr('glass.resultUnknown') }}</span>
                            <select
                                v-model="chosen[index]"
                                :aria-label="tr('glass.chooseCatalog')"
                                :disabled="importingFiles"
                            >
                                <option :value="undefined" disabled>
                                    {{ tr('glass.chooseCatalog') }}
                                </option>
                                <option
                                    v-for="vendor in status?.vendors ?? []"
                                    :key="vendor.catalog"
                                    :value="vendor.catalog"
                                >
                                    {{ vendor.name }}
                                </option>
                            </select>
                            <button
                                type="button"
                                class="primary"
                                :disabled="!chosen[index] || importingFiles"
                                @click="installUnknown(index)"
                            >
                                {{ tr('glass.installAs') }}
                            </button>
                        </template>
                    </li>
                </ul>
            </section>

            <section v-if="status && desktop" class="glass-all">
                <button
                    class="primary"
                    :disabled="!acknowledged || anyBusy || !pending.length"
                    :title="acknowledged ? '' : tr('glass.acknowledgeFirst')"
                    @click="downloadAll"
                >
                    {{
                        allProgress
                            ? tr('glass.downloadingAll', allProgress)
                            : tr('glass.downloadAll', { n: pending.length })
                    }}
                </button>
                <span v-if="!pending.length && !allSummary" class="glass-hint">{{
                    tr('glass.nothingPending')
                }}</span>
                <span
                    v-if="allSummary"
                    :class="allSummary.failed ? 'glass-error' : 'glass-note'"
                    role="status"
                    >{{
                        allSummary.failed
                            ? tr('glass.allSomeFailed', allSummary)
                            : tr('glass.allDone', { n: allSummary.done })
                    }}</span
                >
            </section>

            <ul v-if="status" class="glass-vendors">
                <li v-for="vendor in status.vendors" :key="vendor.catalog" class="glass-vendor">
                    <div class="glass-vendor-head">
                        <h3>{{ vendor.name }}</h3>
                        <code>{{ vendor.catalog }}</code>
                        <span v-if="vendor.error" class="glass-state bad">{{
                            tr('glass.stateBroken')
                        }}</span>
                        <span v-else-if="vendor.installed" class="glass-state good">{{
                            tr('glass.stateInstalled', {
                                n: vendor.installed.glasses,
                                date: installedDate(vendor.installed.installed_at),
                            })
                        }}</span>
                        <span v-else class="glass-state">{{ tr('glass.stateMissing') }}</span>
                    </div>
                    <p class="glass-meta">
                        <template v-if="vendor.installed"
                            >{{ source(vendor.installed.origin) }} ·
                        </template>
                        <button
                            v-if="vendor.terms"
                            type="button"
                            class="glass-link"
                            :class="link"
                            @click="visit(vendor, vendor.terms)"
                        >
                            {{ tr('glass.terms') }}
                        </button>
                        <span v-else>{{ tr('glass.noTerms') }}</span>
                    </p>
                    <div class="glass-actions">
                        <button
                            v-if="vendor.download"
                            class="primary"
                            :disabled="!acknowledged || anyBusy"
                            :title="acknowledged ? vendor.download : tr('glass.acknowledgeFirst')"
                            @click="download(vendor)"
                        >
                            {{
                                busy[vendor.catalog] === 'download'
                                    ? tr('glass.downloading')
                                    : vendor.installed
                                      ? tr('glass.redownload')
                                      : tr('glass.download')
                            }}
                        </button>
                        <button
                            :class="
                                desktop ? '' : 'primary tw:inline-flex tw:items-center tw:gap-1.5'
                            "
                            @click="visit(vendor, vendor.page)"
                        >
                            {{ tr('glass.openPage')
                            }}<ExternalLink v-if="!desktop" :size="13" aria-hidden="true" />
                        </button>
                        <button :disabled="anyBusy || importingFiles" @click="importFile(vendor)">
                            {{
                                busy[vendor.catalog] === 'import'
                                    ? tr('glass.importing')
                                    : tr('glass.import')
                            }}
                        </button>
                        <button
                            v-if="vendor.installed || vendor.error"
                            :disabled="anyBusy"
                            @click="remove(vendor)"
                        >
                            {{ tr('glass.remove') }}
                        </button>
                    </div>
                    <p v-if="desktop && !vendor.download" class="glass-hint">
                        {{ tr('glass.noDirectLink') }}
                    </p>
                    <p v-if="notes[vendor.catalog]" class="glass-note" role="status">
                        {{ notes[vendor.catalog] }}
                    </p>
                    <p v-if="failures[vendor.catalog]" class="glass-error" role="alert">
                        {{ failures[vendor.catalog] }}
                    </p>
                    <p v-if="vendor.error" class="glass-error">{{ vendor.error }}</p>
                    <details v-if="vendor.warnings.length" class="glass-warnings">
                        <summary>
                            {{ tr('glass.warnings', { n: vendor.warnings.length }) }}
                        </summary>
                        <ul>
                            <li v-for="(w, i) in vendor.warnings" :key="i">
                                {{
                                    tr('glass.warningLine', {
                                        line: w.line,
                                        glass: w.glass || '—',
                                        message: w.message,
                                    })
                                }}
                            </li>
                        </ul>
                    </details>
                </li>
            </ul>
        </main>
        <footer class="settings-footer">
            <span v-if="closeError" class="glass-error" role="alert">{{ closeError }}</span>
            <div class="spacer"></div>
            <button v-if="status?.prompt" :disabled="anyBusy" @click="close(true)">
                {{ tr('glass.skip') }}
            </button>
            <button @click="close(false)">{{ tr('common.close') }}</button>
        </footer>
    </div>
</template>

<style scoped>
.glass-content {
    display: grid;
    align-content: start;
    gap: 16px;
}
.glass-notice {
    max-width: 720px;
    padding: 12px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--panel);
    font-size: 12px;
    line-height: 1.6;
}
.glass-notice h2 {
    font-size: 14px;
    margin: 0 0 6px;
}
.glass-notice p {
    margin: 0 0 6px;
}
.glass-ack {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-top: 10px;
    font-weight: 600;
}
.glass-ack input {
    min-height: 0;
    margin: 3px 0 0;
    width: 14px;
    height: 14px;
    flex: none;
    accent-color: var(--accent);
}
.glass-all {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    max-width: 720px;
    font-size: 12px;
}
.glass-all .glass-hint,
.glass-all .glass-note,
.glass-all .glass-error {
    margin: 0;
}
.glass-vendors {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 10px;
    max-width: 720px;
}
.glass-vendor {
    padding: 10px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font-size: 12px;
}
.glass-vendor-head {
    display: flex;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
}
.glass-vendor-head h3 {
    font-size: 13px;
    margin: 0;
}
.glass-vendor-head code {
    font-size: 11px;
    color: var(--muted);
}
.glass-state {
    margin-left: auto;
    color: var(--muted);
}
.glass-state.good {
    color: var(--positive);
}
.glass-state.bad,
.glass-error {
    color: var(--danger);
}
.glass-meta,
.glass-hint {
    margin: 4px 0 8px;
    color: var(--muted);
}
.glass-link {
    border: 0;
    background: transparent;
    padding: 0;
    min-height: 0;
    font: inherit;
}
.glass-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
}
.glass-note,
.glass-error {
    margin: 6px 0 0;
    overflow-wrap: anywhere;
}
.glass-warnings {
    margin-top: 6px;
    color: var(--muted);
}
.glass-warnings ul {
    margin: 4px 0 0;
    padding-left: 18px;
    max-height: 140px;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 11px;
}
</style>
