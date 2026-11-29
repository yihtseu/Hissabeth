import { computed, onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue';

/** Nearest ancestor that scrolls vertically, or null at the document. */
function scrollParent(el: Element): HTMLElement | null {
    for (let p = el.parentElement; p; p = p.parentElement) {
        const y = getComputedStyle(p).overflowY;
        if (y === 'auto' || y === 'scroll') return p;
    }
    return null;
}

/** Height of what follows `el` inside its parent, so it stays in view below the stage. */
function trailing(el: Element): number {
    let sum = 0;
    for (let s = el.nextElementSibling; s; s = s.nextElementSibling) {
        if (!(s instanceof HTMLElement) || s.offsetParent === null) continue;
        const style = getComputedStyle(s);
        if (style.position === 'absolute' || style.position === 'fixed') continue;
        sum +=
            s.offsetHeight +
            (parseFloat(style.marginTop) || 0) +
            (parseFloat(style.marginBottom) || 0);
    }
    return sum;
}

/**
 * Height of a drawing stage: by default it fills the scrolling pane down to
 * its bottom edge, leaving room for what follows it, and a drag on its handle
 * sets a height that is remembered per `key`. Double-clicking the handle
 * returns to fitting the pane.
 */
export function useStageHeight(
    target: Readonly<Ref<Element | null | undefined>>,
    key: string,
    limits: { min: number; max: number; fallback: number },
) {
    const storageKey = `hissabeth.stageHeight.${key}`;
    const read = (): number | null => {
        try {
            const v = Number(localStorage.getItem(storageKey));
            return Number.isFinite(v) && v > 0 ? v : null;
        } catch {
            return null;
        }
    };
    const chosen = ref<number | null>(read());
    const fitted = ref<number | null>(null);
    const clamp = (v: number) => Math.round(Math.min(limits.max, Math.max(limits.min, v)));
    const height = computed(() => clamp(chosen.value ?? fitted.value ?? limits.fallback));

    let scroller: HTMLElement | null = null;
    let frame = 0;
    const measure = () => {
        cancelAnimationFrame(frame);
        frame = requestAnimationFrame(() => {
            const el = target.value as HTMLElement | null;
            if (!el || el.getClientRects().length === 0) return;
            scroller ??= scrollParent(el);
            if (!scroller) return;
            const box = scroller.getBoundingClientRect();
            const top = el.getBoundingClientRect().top - box.top + scroller.scrollTop;
            const pad = parseFloat(getComputedStyle(scroller).paddingBottom) || 0;
            let tail = trailing(el);
            for (let p = el.parentElement; p && p !== scroller; p = p.parentElement) {
                const style = getComputedStyle(p);
                tail +=
                    (parseFloat(style.paddingBottom) || 0) +
                    (parseFloat(style.borderBottomWidth) || 0);
            }
            fitted.value = scroller.clientHeight - top - tail - pad - 6;
        });
    };
    const observer = new ResizeObserver(measure);
    onMounted(() => {
        watch(
            target,
            (el, old) => {
                if (old) observer.unobserve(old);
                if (!el) return;
                observer.observe(el);
                if (el.parentElement) observer.observe(el.parentElement);
                scroller = scrollParent(el);
                if (scroller) observer.observe(scroller);
                measure();
            },
            { immediate: true },
        );
    });
    onBeforeUnmount(() => {
        observer.disconnect();
        cancelAnimationFrame(frame);
    });

    /** Pointer-down on the resize handle: drag to set the height. */
    function startResize(event: PointerEvent): void {
        if (event.button !== 0) return;
        const handle = event.currentTarget as HTMLElement;
        handle.setPointerCapture(event.pointerId);
        const y0 = event.clientY;
        const h0 = height.value;
        const moveTo = (e: PointerEvent) => {
            chosen.value = clamp(h0 + e.clientY - y0);
        };
        const stop = () => {
            handle.removeEventListener('pointermove', moveTo);
            handle.removeEventListener('pointerup', stop);
            handle.removeEventListener('pointercancel', stop);
            try {
                if (chosen.value) localStorage.setItem(storageKey, String(chosen.value));
            } catch {
                /* the height still applies for this session */
            }
        };
        handle.addEventListener('pointermove', moveTo);
        handle.addEventListener('pointerup', stop);
        handle.addEventListener('pointercancel', stop);
        event.preventDefault();
    }
    /** Keyboard resize on the focused handle, in 20 px steps. */
    function keyResize(event: KeyboardEvent): void {
        const step = event.key === 'ArrowUp' ? -20 : event.key === 'ArrowDown' ? 20 : 0;
        if (!step) return;
        event.preventDefault();
        chosen.value = clamp(height.value + step);
        try {
            localStorage.setItem(storageKey, String(chosen.value));
        } catch {
            /* session only */
        }
    }
    /** Back to filling the pane. */
    function resetHeight(): void {
        chosen.value = null;
        try {
            localStorage.removeItem(storageKey);
        } catch {
            /* nothing stored */
        }
        measure();
    }
    return { height, startResize, keyResize, resetHeight };
}
