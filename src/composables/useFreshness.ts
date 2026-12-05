import { computed, ref, watch, type Ref } from 'vue';
import { callTool, hasBackend } from '../api';
import { listenEvent } from '../platform/events';
import { tr } from '../i18n';
import type { FreshnessPart, InputHashes } from '../bench';

/** Bumped on every workspace or glass catalog change so cached answers are asked again. */
const epoch = ref(0);
/** Settles once the change listeners are registered (or failed to be). */
let following: Promise<void> | undefined;
/** One answer per hash set and epoch, shared by every card showing it. */
const answers = new Map<string, Promise<FreshnessPart[] | undefined>>();

function refresh(): void {
    answers.clear();
    epoch.value++;
}

function follow(): Promise<void> {
    if (!hasBackend()) return Promise.resolve();
    // Installed glass catalogs are physical inputs too.
    following ??= Promise.all(
        ['workspace-changed', 'glass-catalogs-changed'].map((event) => listenEvent(event, refresh)),
    ).then(
        () => undefined,
        () => {
            following = undefined;
        },
    );
    return following;
}

function ask(hashes: InputHashes): Promise<FreshnessPart[] | undefined> {
    const key = `${hashes.physical}:${hashes.targets}:${hashes.budget}:${hashes.tolerances ?? ''}`;
    let answer = answers.get(key);
    if (!answer) {
        answer = callTool('result_freshness', { input_hashes: hashes }).then(
            (r) => r.changed,
            // An old or foreign result the service cannot judge is left unmarked.
            () => undefined,
        );
        answers.set(key, answer);
    }
    return answer;
}

/**
 * Which inputs of a saved result changed since it was computed: empty while
 * current, undefined when unknown (no hashes, a draft, or outside the app).
 */
export function useFreshness(
    source: Ref<{ inputHashes?: InputHashes; saved?: boolean }>,
): Ref<FreshnessPart[] | undefined> {
    const changed = ref<FreshnessPart[]>();
    watch(
        [() => source.value.inputHashes, () => source.value.saved, epoch],
        async ([hashes, saved], _old, onCleanup) => {
            let live = true;
            onCleanup(() => (live = false));
            if (!hashes || saved === false || !hasBackend()) {
                changed.value = undefined;
                return;
            }
            // Ask only once changes are heard, so none slips in between.
            await follow();
            if (!live) return;
            const parts = await ask(hashes);
            if (live) changed.value = parts;
        },
        { immediate: true },
    );
    return changed;
}

/** The stale badge text for changed parts, or '' while current or unknown. */
export function useStaleLabel(changed: Ref<FreshnessPart[] | undefined>): Ref<string> {
    return computed(() =>
        changed.value?.length
            ? tr('chat.stale', {
                  parts: changed.value
                      .map((p) => tr(`chat.stalePart.${p}`))
                      .join(tr('chat.staleJoin')),
              })
            : '',
    );
}
