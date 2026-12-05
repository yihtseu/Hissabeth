import { ref } from 'vue';

export type WebModalKind = 'settings' | 'glass' | null;

export const activeWebModal = ref<WebModalKind>(null);
export function openWebSettings(): void {
    activeWebModal.value = 'settings';
}

export function openWebGlassCatalogs(): void {
    activeWebModal.value = 'glass';
}

export function closeWebModal(): void {
    activeWebModal.value = null;
}
