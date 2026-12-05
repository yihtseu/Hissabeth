import { ref } from 'vue';

export interface ToastItem {
    id: number;
    message: string;
    tone: 'ok' | 'info' | 'error';
}

export const toasts = ref<ToastItem[]>([]);
let nextToastId = 1;

export function notify(
    message: string,
    tone: 'ok' | 'info' | 'error' = 'ok',
    durationMs = 4000,
): void {
    const text = message.trim();
    if (!text) return;
    const id = nextToastId++;
    toasts.value = [...toasts.value.slice(-3), { id, message: text, tone }];
    if (durationMs > 0) {
        setTimeout(() => dismissToast(id), durationMs);
    }
}

export function dismissToast(id: number): void {
    toasts.value = toasts.value.filter((item) => item.id !== id);
}
