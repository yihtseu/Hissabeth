import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
    buildSafeTriangle,
    isPointInSafeTriangle,
    isPointInTriangle,
    useSafeMenu,
    type Rect,
} from './useSafeMenu';

const SUBMENU_RIGHT: Rect = { left: 240, top: 80, right: 440, bottom: 240 };
const SUBMENU_LEFT: Rect = { left: 20, top: 80, right: 200, bottom: 240 };

describe('safe triangle geometry', () => {
    it('detects points inside and outside a triangle', () => {
        const a = { x: 100, y: 100 };
        const b = { x: 240, y: 80 };
        const c = { x: 240, y: 240 };
        expect(isPointInTriangle({ x: 180, y: 140 }, a, b, c)).toBe(true);
        expect(isPointInTriangle({ x: 100, y: 180 }, a, b, c)).toBe(false);
        expect(isPointInTriangle({ x: 180, y: 50 }, a, b, c)).toBe(false);
    });

    it('builds safe triangle toward right-side submenu', () => {
        const anchor = { x: 120, y: 100 };
        const [a, b, c] = buildSafeTriangle(anchor, SUBMENU_RIGHT, 4);
        expect(a).toEqual(anchor);
        expect(b).toEqual({ x: 240, y: 76 });
        expect(c).toEqual({ x: 240, y: 244 });
        // Moving diagonally down-right across sibling items toward submenu bottom
        expect(isPointInSafeTriangle({ x: 180, y: 150 }, anchor, SUBMENU_RIGHT, 4)).toBe(true);
        // Moving straight down to a sibling item
        expect(isPointInSafeTriangle({ x: 118, y: 150 }, anchor, SUBMENU_RIGHT, 4)).toBe(false);
    });

    it('builds safe triangle toward left-side submenu', () => {
        const anchor = { x: 300, y: 100 };
        expect(isPointInSafeTriangle({ x: 250, y: 150 }, anchor, SUBMENU_LEFT, 4)).toBe(true);
        expect(isPointInSafeTriangle({ x: 305, y: 150 }, anchor, SUBMENU_LEFT, 4)).toBe(false);
    });
});

describe('useSafeMenu delays and safe triangle', () => {
    beforeEach(() => {
        vi.useFakeTimers();
    });
    afterEach(() => {
        vi.useRealTimers();
    });

    it('applies open delay before opening a submenu', () => {
        const menu = useSafeMenu({ openDelay: 120, closeDelay: 220 });
        menu.onItemEnter('inspect', { x: 120, y: 100 }, () => null);
        vi.advanceTimersByTime(119);
        expect(menu.openSubmenuId.value).toBeNull();
        vi.advanceTimersByTime(1);
        expect(menu.openSubmenuId.value).toBe('inspect');
        menu.cleanup();
    });

    it('applies close delay and cancels close when entering submenu', () => {
        const menu = useSafeMenu({ openDelay: 120, closeDelay: 220 });
        menu.openImmediate('inspect');
        menu.onMenuLeave();
        vi.advanceTimersByTime(150);
        expect(menu.openSubmenuId.value).toBe('inspect');
        menu.onSubmenuEnter();
        vi.advanceTimersByTime(300);
        expect(menu.openSubmenuId.value).toBe('inspect');

        menu.onMenuLeave();
        vi.advanceTimersByTime(220);
        expect(menu.openSubmenuId.value).toBeNull();
        menu.cleanup();
    });

    it('keeps submenu B open when pointer crosses sibling item inside safe triangle', () => {
        const menu = useSafeMenu({ openDelay: 120, closeDelay: 220 });
        // Hover parent item A ("inspect") and wait for openDelay
        menu.onItemEnter('inspect', { x: 120, y: 100 }, () => SUBMENU_RIGHT);
        vi.advanceTimersByTime(120);
        expect(menu.openSubmenuId.value).toBe('inspect');

        // Move diagonally toward submenu B, passing over sibling item C ("design")
        menu.onItemEnter('design', { x: 180, y: 140 }, () => SUBMENU_RIGHT);
        vi.advanceTimersByTime(150);
        // Still kept open because pointer was inside the safe triangle
        expect(menu.openSubmenuId.value).toBe('inspect');

        // Arrive inside submenu B: cancels pending switch permanently
        menu.onSubmenuEnter();
        vi.advanceTimersByTime(500);
        expect(menu.openSubmenuId.value).toBe('inspect');
        menu.cleanup();
    });

    it('switches to sibling item after openDelay when pointer moves straight down outside safe triangle', () => {
        const menu = useSafeMenu({ openDelay: 120, closeDelay: 220 });
        menu.onItemEnter('inspect', { x: 120, y: 100 }, () => SUBMENU_RIGHT);
        vi.advanceTimersByTime(120);
        expect(menu.openSubmenuId.value).toBe('inspect');

        // Move straight down to sibling item C ("design"), outside the safe triangle
        menu.onItemEnter('design', { x: 118, y: 140 }, () => SUBMENU_RIGHT);
        vi.advanceTimersByTime(120);
        expect(menu.openSubmenuId.value).toBe('design');
        menu.cleanup();
    });
});
