import DefaultTheme from 'vitepress/theme';
import type { Theme } from 'vitepress';
import Landing from './components/Landing.vue';
import DownloadPage from './components/DownloadPage.vue';
import Redirect from './components/Redirect.vue';
import './styles/landing.css';
import './styles/theme.css';

export default {
    extends: DefaultTheme,
    enhanceApp({ app }) {
        app.component('Landing', Landing);
        app.component('DownloadPage', DownloadPage);
        app.component('Redirect', Redirect);
    },
} satisfies Theme;
