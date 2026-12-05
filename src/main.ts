import { createApp } from 'vue';
import { createPinia } from 'pinia';
import { i18n } from './i18n';
import { usePreferencesStore } from './stores/preferences';
import { inDesktop } from './api';
import { registerGlassFileLaunches } from './platform/glassImport';
import './styles.css';
import './tailwind.css';
import 'splitpanes/dist/splitpanes.css';
async function boot(): Promise<void> {
    if (!inDesktop() && import.meta.env.PROD && 'serviceWorker' in navigator) {
        void navigator.serviceWorker.register('/sw.js').catch(() => undefined);
    }
    if (!inDesktop()) registerGlassFileLaunches();
    const pinia = createPinia();
    const preferences = usePreferencesStore(pinia);
    await preferences.init();
    i18n.global.locale.value = preferences.preferences.locale;
    const view = new URLSearchParams(location.search).get('window');
    const component =
        view === 'settings'
            ? (await import('./SettingsApp.vue')).default
            : view === 'glass'
              ? (await import('./GlassCatalogsApp.vue')).default
              : (await import('./App.vue')).default;
    createApp(component).use(pinia).use(i18n).mount('#app');
}
void boot();
