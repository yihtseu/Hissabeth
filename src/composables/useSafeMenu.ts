import { getCurrentInstance, onBeforeUnmount, ref } from 'vue';

export interface Point {
    x: number;
    y: number;
}

export interface Rect {
    left: number;
    top: number;
    right: number;
    bottom: number;
}

export interface SafeMenuOptions {
    /** Delay (ms) before opening a hovered submenu. */
    openDelay?: number;
    /** Delay (ms) before closing an open submenu when leaving its region. */
    closeDelay?: number;
    /** Extra vertical tolerance (px) on submenu top/bottom vertices for the safe triangle. */
    trianglePad?: number;
}

function cross(o: Point, a: Point, b: Point): number {
    return (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
}

/**
 * Exact 2D point-in-triangle test (inclusive of edges, winding-order agnostic).
 */
export function isPointInTriangle(p: Point, a: Point, b: Point, c: Point): boolean {
    const d1 = cross(p, a, b);
    const d2 = cross(p, b, c);
    const d3 = cross(p, c, a);
    const hasNeg = d1 < 0 || d2 < 0 || d3 < 0;
    const hasPos = d1 > 0 || d2 > 0 || d3 > 0;
    return !(hasNeg && hasPos);
}

/**
 * Build the safe triangle connecting `anchor` (pointer coordinate in the parent menu)
 * to the near-edge top and bottom vertices of `submenuRect`.
 */
export function buildSafeTriangle(
    anchor: Point,
    submenuRect: Rect,
    pad = 4,
): [Point, Point, Point] {
    const submenuOnRight = submenuRect.left >= anchor.x;
    const edgeX = submenuOnRight ? submenuRect.left : submenuRect.right;
    const topVertex: Point = { x: edgeX, y: submenuRect.top - pad };
    const bottomVertex: Point = { x: edgeX, y: submenuRect.bottom + pad };
    return [anchor, topVertex, bottomVertex];
}

/**
 * Returns true if `cursor` lies inside the safe triangle formed by `anchor` and
 * the upper/lower edge endpoints of `submenuRect`.
 */
export function isPointInSafeTriangle(
    cursor: Point,
    anchor: Point,
    submenuRect: Rect,
    pad = 4,
): boolean {
    const [a, b, c] = buildSafeTriangle(anchor, submenuRect, pad);
    return isPointInTriangle(cursor, a, b, c);
}

/**
 * Desktop multi-level menu controller implementing:
 * 1. Open delay (prevents accidental flicker while scanning items)
 * 2. Close delay (grace period when cursor briefly exits menu bounds)
 * 3. Safe triangle (keeps submenu B open while moving diagonally from parent item A toward B)
 */
export function useSafeMenu(options: SafeMenuOptions = {}) {
    const openDelay = options.openDelay ?? 120;
    const closeDelay = options.closeDelay ?? 220;
    const trianglePad = options.trianglePad ?? 4;

    const openSubmenuId = ref<string | null>(null);

    let anchorPoint: Point | null = null;
    let pendingTargetId: string | null | undefined = undefined;
    let openTimer: ReturnType<typeof setTimeout> | null = null;
    let closeTimer: ReturnType<typeof setTimeout> | null = null;
    let settleTimer: ReturnType<typeof setTimeout> | null = null;

    function clearTimers(): void {
        if (openTimer !== null) {
            clearTimeout(openTimer);
            openTimer = null;
        }
        if (closeTimer !== null) {
            clearTimeout(closeTimer);
            closeTimer = null;
        }
        if (settleTimer !== null) {
            clearTimeout(settleTimer);
            settleTimer = null;
        }
    }

    function scheduleSwitch(targetId: string | null, cursor: Point): void {
        if (openTimer !== null) {
            clearTimeout(openTimer);
            openTimer = null;
        }
        if (settleTimer !== null) {
            clearTimeout(settleTimer);
            settleTimer = null;
        }
        pendingTargetId = targetId;
        openTimer = setTimeout(() => {
            openTimer = null;
            openSubmenuId.value = targetId;
            anchorPoint = targetId !== null ? cursor : null;
            pendingTargetId = undefined;
        }, openDelay);
    }

    function onItemEnter(
        targetId: string | null,
        cursor: Point,
        getOpenSubmenuRect: () => Rect | null,
    ): void {
        if (closeTimer !== null) {
            clearTimeout(closeTimer);
            closeTimer = null;
        }

        const current = openSubmenuId.value;
        if (targetId === current) {
            if (openTimer !== null) {
                clearTimeout(openTimer);
                openTimer = null;
            }
            if (settleTimer !== null) {
                clearTimeout(settleTimer);
                settleTimer = null;
            }
            pendingTargetId = undefined;
            if (current !== null) {
                anchorPoint = cursor;
            }
            return;
        }

        if (current !== null && anchorPoint !== null) {
            const rect = getOpenSubmenuRect();
            if (rect && isPointInSafeTriangle(cursor, anchorPoint, rect, trianglePad)) {
                // Inside safe triangle: keep submenu B open, defer switching to sibling item.
                pendingTargetId = targetId;
                anchorPoint = cursor;
                if (openTimer !== null) {
                    clearTimeout(openTimer);
                    openTimer = null;
                }
                if (settleTimer !== null) {
                    clearTimeout(settleTimer);
                }
                // If the user stops inside the triangle over a sibling item, eventually switch.
                settleTimer = setTimeout(() => {
                    settleTimer = null;
                    if (pendingTargetId !== undefined) {
                        openSubmenuId.value = pendingTargetId;
                        anchorPoint = pendingTargetId !== null ? cursor : null;
                        pendingTargetId = undefined;
                    }
                }, closeDelay);
                return;
            }
        }

        scheduleSwitch(targetId, cursor);
    }

    function onPointerMove(
        cursor: Point,
        hoveredTargetId: string | null,
        getOpenSubmenuRect: () => Rect | null,
    ): void {
        const current = openSubmenuId.value;
        if (current === null) return;

        if (hoveredTargetId === current) {
            anchorPoint = cursor;
            return;
        }

        const rect = getOpenSubmenuRect();
        if (anchorPoint && rect && isPointInSafeTriangle(cursor, anchorPoint, rect, trianglePad)) {
            anchorPoint = cursor;
            return;
        }

        // Pointer left the safe triangle while over another item: proceed with delayed switch.
        if (pendingTargetId !== undefined && openTimer === null) {
            scheduleSwitch(hoveredTargetId, cursor);
        }
    }

    function onSubmenuEnter(): void {
        clearTimers();
        pendingTargetId = undefined;
    }

    function onMenuLeave(): void {
        if (openTimer !== null) {
            clearTimeout(openTimer);
            openTimer = null;
        }
        if (settleTimer !== null) {
            clearTimeout(settleTimer);
            settleTimer = null;
        }
        pendingTargetId = undefined;
        if (openSubmenuId.value === null) return;
        if (closeTimer !== null) clearTimeout(closeTimer);
        closeTimer = setTimeout(() => {
            closeTimer = null;
            openSubmenuId.value = null;
            anchorPoint = null;
        }, closeDelay);
    }

    function openImmediate(id: string): void {
        clearTimers();
        pendingTargetId = undefined;
        openSubmenuId.value = id;
    }

    function closeImmediate(): void {
        clearTimers();
        pendingTargetId = undefined;
        openSubmenuId.value = null;
        anchorPoint = null;
    }

    if (getCurrentInstance()) {
        onBeforeUnmount(clearTimers);
    }

    return {
        openSubmenuId,
        onItemEnter,
        onPointerMove,
        onSubmenuEnter,
        onMenuLeave,
        openImmediate,
        closeImmediate,
        cleanup: clearTimers,
    };
}
