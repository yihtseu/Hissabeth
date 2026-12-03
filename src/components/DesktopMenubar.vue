<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref } from 'vue';
import { ChevronRight } from './icons';
import { useEventListener } from '@vueuse/core';
import { useSafeMenu, type Rect } from '../composables/useSafeMenu';

export interface DesktopMenuItem {
    id: string;
    label: string;
    shortcut?: string;
    checked?: boolean;
    disabled?: boolean;
    /** Optional vertical spacing group break (replaces divider lines with whitespace). */
    groupBreak?: boolean;
    action?: () => void;
    children?: DesktopMenuItem[];
}

export interface DesktopTopMenu {
    id: string;
    label: string;
    items: DesktopMenuItem[];
}

const props = defineProps<{
    menus: DesktopTopMenu[];
    label: string;
}>();

const rootRef = ref<HTMLElement | null>(null);
const activeTopId = ref<string | null>(null);
const hoveredItemId = ref<string | null>(null);
const submenuEls = new Map<string, HTMLElement>();

const safeMenu = useSafeMenu({
    openDelay: 120,
    closeDelay: 220,
    trianglePad: 4,
});

function setSubmenuEl(id: string, el: unknown): void {
    if (el instanceof HTMLElement) {
        submenuEls.set(id, el);
    } else {
        submenuEls.delete(id);
    }
}

function getOpenSubmenuRect(): Rect | null {
    const openId = safeMenu.openSubmenuId.value;
    if (!openId) return null;
    const el = submenuEls.get(openId);
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
}

// ---- focus helpers ---------------------------------------------------------

const ENABLED_ITEM = '.desktop-menu-item:not(:disabled)';

function triggerEl(menuId: string): HTMLElement | null {
    return rootRef.value?.querySelector<HTMLElement>(`[data-menu-trigger="${menuId}"]`) ?? null;
}

function panelItems(menuId: string): HTMLElement[] {
    const panel = rootRef.value?.querySelector(`[data-menu-panel="${menuId}"]`);
    return panel
        ? Array.from(
              panel.querySelectorAll<HTMLElement>(`:scope > .desktop-menu-row > ${ENABLED_ITEM}`),
          )
        : [];
}

function submenuItems(itemId: string): HTMLElement[] {
    const panel = submenuEls.get(itemId);
    return panel ? Array.from(panel.querySelectorAll<HTMLElement>(`:scope > ${ENABLED_ITEM}`)) : [];
}

function focusIn(items: HTMLElement[], which: 'first' | 'last'): void {
    (which === 'first' ? items[0] : items[items.length - 1])?.focus();
}

function moveFocus(items: HTMLElement[], current: EventTarget | null, delta: number): void {
    if (!items.length) return;
    const index = items.indexOf(current as HTMLElement);
    const next =
        index < 0
            ? delta > 0
                ? 0
                : items.length - 1
            : (index + delta + items.length) % items.length;
    items[next].focus();
}

function adjacentMenuId(menuId: string, delta: number): string | null {
    const index = props.menus.findIndex((m) => m.id === menuId);
    if (index < 0 || !props.menus.length) return null;
    return props.menus[(index + delta + props.menus.length) % props.menus.length].id;
}

// ---- open / close ----------------------------------------------------------

function closeAll(): void {
    activeTopId.value = null;
    hoveredItemId.value = null;
    safeMenu.closeImmediate();
}

function openTopMenu(id: string, focus: 'first' | 'last' | null = null): void {
    activeTopId.value = id;
    hoveredItemId.value = null;
    safeMenu.closeImmediate();
    if (focus) void nextTick(() => focusIn(panelItems(id), focus));
}

function toggleTopMenu(id: string): void {
    if (activeTopId.value === id) {
        closeAll();
    } else {
        openTopMenu(id);
    }
}

/** Closes everything and returns focus to the top-level trigger the user came from. */
function closeToTrigger(menuId: string): void {
    closeAll();
    triggerEl(menuId)?.focus();
}

function openSubmenu(itemId: string, focusFirst: boolean): void {
    safeMenu.openImmediate(itemId);
    hoveredItemId.value = itemId;
    if (focusFirst) void nextTick(() => focusIn(submenuItems(itemId), 'first'));
}

// ---- pointer ---------------------------------------------------------------

function onTopTriggerEnter(id: string): void {
    if (activeTopId.value !== null && activeTopId.value !== id) {
        openTopMenu(id);
    }
}

// Top-level menus stay open until an outside click, Escape or a selection, like native menu bars;
// only the submenu uses hover intent.
function onMenuAreaLeave(): void {
    safeMenu.onMenuLeave();
}

function onParentItemEnter(item: DesktopMenuItem, event: PointerEvent): void {
    hoveredItemId.value = item.id;
    const targetSubmenuId = item.children?.length && !item.disabled ? item.id : null;
    safeMenu.onItemEnter(
        targetSubmenuId,
        { x: event.clientX, y: event.clientY },
        getOpenSubmenuRect,
    );
}

function onParentListMove(event: PointerEvent): void {
    const activeMenu = props.menus.find((m) => m.id === activeTopId.value);
    const hovered = activeMenu?.items.find((it) => it.id === hoveredItemId.value);
    const hoveredTarget = hovered?.children?.length && !hovered.disabled ? hovered.id : null;
    safeMenu.onPointerMove(
        { x: event.clientX, y: event.clientY },
        hoveredTarget,
        getOpenSubmenuRect,
    );
}

function onSubmenuEnter(): void {
    safeMenu.onSubmenuEnter();
}

function onSelectItem(item: DesktopMenuItem): void {
    if (item.disabled) return;
    if (item.children?.length) {
        openSubmenu(item.id, false);
        return;
    }
    const fn = item.action;
    closeAll();
    fn?.();
}

// ---- keyboard --------------------------------------------------------------

function onTriggerKeydown(menuId: string, event: KeyboardEvent): void {
    switch (event.key) {
        case 'ArrowDown':
        case 'Enter':
        case ' ':
            event.preventDefault();
            openTopMenu(menuId, 'first');
            break;
        case 'ArrowUp':
            event.preventDefault();
            openTopMenu(menuId, 'last');
            break;
        case 'ArrowRight':
        case 'ArrowLeft': {
            event.preventDefault();
            const next = adjacentMenuId(menuId, event.key === 'ArrowRight' ? 1 : -1);
            if (!next) break;
            if (activeTopId.value !== null) openTopMenu(next);
            triggerEl(next)?.focus();
            break;
        }
    }
}

/** Shared by both menu levels: list movement, Escape and Tab. Returns true when handled. */
function handleListKey(items: HTMLElement[], event: KeyboardEvent): boolean {
    switch (event.key) {
        case 'ArrowDown':
            moveFocus(items, event.currentTarget, 1);
            break;
        case 'ArrowUp':
            moveFocus(items, event.currentTarget, -1);
            break;
        case 'Home':
            focusIn(items, 'first');
            break;
        case 'End':
            focusIn(items, 'last');
            break;
        case 'Tab':
            // Let Tab leave the menu bar naturally, closing the menu behind it.
            closeAll();
            return true;
        default:
            return false;
    }
    event.preventDefault();
    return true;
}

function onParentItemKeydown(menuId: string, item: DesktopMenuItem, event: KeyboardEvent): void {
    if (handleListKey(panelItems(menuId), event)) return;
    const hasSubmenu = !!item.children?.length && !item.disabled;
    switch (event.key) {
        case 'ArrowRight':
            event.preventDefault();
            if (hasSubmenu) {
                openSubmenu(item.id, true);
            } else {
                const next = adjacentMenuId(menuId, 1);
                if (next) openTopMenu(next, 'first');
            }
            break;
        case 'ArrowLeft': {
            event.preventDefault();
            const prev = adjacentMenuId(menuId, -1);
            if (prev) openTopMenu(prev, 'first');
            break;
        }
        case 'Escape':
            event.preventDefault();
            event.stopPropagation();
            closeToTrigger(menuId);
            break;
        case 'Enter':
        case ' ':
            event.preventDefault();
            if (hasSubmenu) {
                openSubmenu(item.id, true);
            } else {
                // Restore focus before the action so a dialog it opens keeps focus.
                triggerEl(menuId)?.focus();
                onSelectItem(item);
            }
            break;
    }
}

function onSubmenuItemKeydown(
    menuId: string,
    parent: DesktopMenuItem,
    child: DesktopMenuItem,
    event: KeyboardEvent,
): void {
    if (handleListKey(submenuItems(parent.id), event)) return;
    switch (event.key) {
        case 'ArrowLeft':
        case 'Escape': {
            event.preventDefault();
            event.stopPropagation();
            safeMenu.closeImmediate();
            const parentEl = panelItems(menuId).find((el) => el.dataset.itemId === parent.id);
            parentEl?.focus();
            break;
        }
        case 'ArrowRight': {
            event.preventDefault();
            const next = adjacentMenuId(menuId, 1);
            if (next) openTopMenu(next, 'first');
            break;
        }
        case 'Enter':
        case ' ':
            event.preventDefault();
            triggerEl(menuId)?.focus();
            onSelectItem(child);
            break;
    }
}

useEventListener(document, 'pointerdown', (event: PointerEvent) => {
    if (activeTopId.value === null) return;
    const target = event.target as Node | null;
    if (rootRef.value && target && !rootRef.value.contains(target)) {
        closeAll();
    }
});

useEventListener(document, 'keydown', (event: KeyboardEvent) => {
    if (event.key === 'Escape' && activeTopId.value !== null) {
        closeAll();
    }
});

onBeforeUnmount(() => {
    safeMenu.cleanup();
});
</script>

<template>
    <nav
        ref="rootRef"
        class="desktop-menubar"
        role="menubar"
        :aria-label="label"
        @pointerleave="onMenuAreaLeave"
    >
        <div v-for="menu in menus" :key="menu.id" class="desktop-menu-slot">
            <button
                type="button"
                role="menuitem"
                class="desktop-menu-trigger"
                :aria-expanded="activeTopId === menu.id"
                aria-haspopup="menu"
                :data-state="activeTopId === menu.id ? 'open' : 'closed'"
                :data-menu-trigger="menu.id"
                @click="toggleTopMenu(menu.id)"
                @keydown="onTriggerKeydown(menu.id, $event)"
                @pointerenter="onTopTriggerEnter(menu.id)"
            >
                {{ menu.label }}
            </button>

            <div
                v-if="activeTopId === menu.id"
                role="menu"
                class="desktop-menu-panel"
                :data-menu-panel="menu.id"
                @pointermove="onParentListMove"
            >
                <div
                    v-for="item in menu.items"
                    :key="item.id"
                    class="desktop-menu-row"
                    :class="{ 'group-break': item.groupBreak }"
                    @pointerenter="onParentItemEnter(item, $event)"
                >
                    <button
                        type="button"
                        role="menuitem"
                        class="desktop-menu-item"
                        tabindex="-1"
                        :data-item-id="item.id"
                        :class="{
                            'is-active':
                                hoveredItemId === item.id ||
                                safeMenu.openSubmenuId.value === item.id,
                        }"
                        :disabled="item.disabled"
                        :aria-haspopup="item.children?.length ? 'menu' : undefined"
                        :aria-expanded="
                            item.children?.length
                                ? safeMenu.openSubmenuId.value === item.id
                                : undefined
                        "
                        @click="onSelectItem(item)"
                        @keydown="onParentItemKeydown(menu.id, item, $event)"
                    >
                        <span class="desktop-menu-item-label">{{ item.label }}</span>
                        <span class="desktop-menu-item-meta">
                            <span v-if="item.checked" class="desktop-menu-check" aria-hidden="true"
                                >✓</span
                            >
                            <kbd v-if="item.shortcut">{{ item.shortcut }}</kbd>
                            <ChevronRight
                                v-if="item.children?.length"
                                :size="14"
                                aria-hidden="true"
                            />
                        </span>
                    </button>

                    <div
                        v-if="item.children?.length && safeMenu.openSubmenuId.value === item.id"
                        :ref="(el) => setSubmenuEl(item.id, el)"
                        role="menu"
                        class="desktop-submenu-panel"
                        @pointerenter="onSubmenuEnter"
                    >
                        <button
                            v-for="child in item.children"
                            :key="child.id"
                            type="button"
                            role="menuitem"
                            class="desktop-menu-item"
                            tabindex="-1"
                            :class="{ 'group-break': child.groupBreak }"
                            :disabled="child.disabled"
                            @click="onSelectItem(child)"
                            @keydown="onSubmenuItemKeydown(menu.id, item, child, $event)"
                        >
                            <span class="desktop-menu-item-label">{{ child.label }}</span>
                            <span class="desktop-menu-item-meta">
                                <span
                                    v-if="child.checked"
                                    class="desktop-menu-check"
                                    aria-hidden="true"
                                    >✓</span
                                >
                                <kbd v-if="child.shortcut">{{ child.shortcut }}</kbd>
                            </span>
                        </button>
                    </div>
                </div>
            </div>
        </div>
    </nav>
</template>

<style scoped>
.desktop-menubar {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
}

.desktop-menu-slot {
    position: relative;
}

.desktop-menu-trigger {
    border: 0;
    border-radius: var(--radius-sm);
    min-height: 28px;
    padding: 4px 12px;
    background: transparent;
    font-weight: 500;
    font-size: 14px;
    color: var(--text);
}

.desktop-menu-trigger:hover,
.desktop-menu-trigger[data-state='open'] {
    background: var(--hover);
}

.desktop-menu-panel,
.desktop-submenu-panel {
    position: absolute;
    min-width: 224px;
    max-width: calc(100vw - 16px);
    background: var(--panel);
    color: var(--text);
    border-radius: var(--radius);
    padding: 8px;
    z-index: 80;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.12);
    display: flex;
    flex-direction: column;
    gap: 4px;
}

.desktop-menu-panel {
    top: calc(100% + 4px);
    left: 0;
}

.desktop-menu-row {
    position: relative;
}

.desktop-submenu-panel {
    top: -8px;
    left: calc(100% + 4px);
}

.group-break {
    margin-top: 8px;
}

.desktop-menu-item {
    width: 100%;
    border: 0;
    background: transparent;
    border-radius: var(--radius-sm);
    padding: 8px 12px;
    min-height: 32px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    text-align: left;
    font-size: 14px;
    font-weight: 400;
    color: var(--text);
}

.desktop-menu-item:hover:not(:disabled),
.desktop-menu-item.is-active:not(:disabled) {
    background: var(--hover);
}

.desktop-menu-item:disabled {
    opacity: 0.4;
    pointer-events: none;
}

.desktop-menu-item-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}

.desktop-menu-item-meta {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex: none;
    color: var(--muted);
}

.desktop-menu-check {
    color: var(--accent);
    font-weight: 600;
}
</style>
