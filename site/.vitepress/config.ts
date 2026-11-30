import { defineConfig, type DefaultTheme } from 'vitepress';
import tailwindcss from '@tailwindcss/vite';

const base = process.env.SITE_BASE ?? '/';

function asset(path: string): string {
    return `${base}${path.replace(/^\//, '')}`;
}

const enSidebar: DefaultTheme.SidebarItem[] = [
    {
        text: 'Guide',
        items: [
            { text: 'Introduction', link: '/en/guide/' },
            { text: 'Installation', link: '/en/guide/installation' },
            { text: 'Quick start', link: '/en/guide/quick-start' },
            { text: 'Workspace and revisions', link: '/en/guide/workspace' },
            { text: 'Surfaces and profiles', link: '/en/guide/surfaces' },
            { text: 'Fields, pupils and vignetting', link: '/en/guide/fields' },
            { text: 'Materials and catalogs', link: '/en/guide/materials' },
            { text: 'Analysis', link: '/en/guide/analysis' },
            { text: 'Optimization', link: '/en/guide/optimization' },
            { text: 'Tolerancing', link: '/en/guide/tolerancing' },
            { text: 'Laser bench', link: '/en/guide/laser-bench' },
            { text: 'Projects and exchange', link: '/en/guide/projects' },
        ],
    },
    {
        text: 'Agents',
        items: [
            { text: 'Desktop assistant', link: '/en/agents/' },
            { text: 'MCP clients', link: '/en/agents/mcp' },
            { text: 'Headless and CI', link: '/en/agents/headless' },
        ],
    },
    {
        text: 'Reference',
        items: [
            { text: 'Tool catalog', link: '/en/reference/tools' },
            { text: 'Batch scripts', link: '/en/reference/scripts' },
            { text: 'File formats', link: '/en/reference/file-formats' },
        ],
    },
    {
        text: 'Development',
        items: [
            { text: 'Building', link: '/en/development/building' },
            { text: 'Testing', link: '/en/development/testing' },
            { text: 'Releases', link: '/en/development/releases' },
        ],
    },
];

const zhSidebar: DefaultTheme.SidebarItem[] = [
    {
        text: '指南',
        items: [
            { text: '简介', link: '/zh/guide/' },
            { text: '安装', link: '/zh/guide/installation' },
            { text: '快速开始', link: '/zh/guide/quick-start' },
            { text: '工作区与修订', link: '/zh/guide/workspace' },
            { text: '面型与轮廓', link: '/zh/guide/surfaces' },
            { text: '视场、光瞳与渐晕', link: '/zh/guide/fields' },
            { text: '材料与玻璃库', link: '/zh/guide/materials' },
            { text: '分析', link: '/zh/guide/analysis' },
            { text: '优化', link: '/zh/guide/optimization' },
            { text: '公差分析', link: '/zh/guide/tolerancing' },
            { text: '激光实验台', link: '/zh/guide/laser-bench' },
            { text: '项目与交换', link: '/zh/guide/projects' },
        ],
    },
    {
        text: '智能体',
        items: [
            { text: '桌面助手', link: '/zh/agents/' },
            { text: 'MCP 客户端', link: '/zh/agents/mcp' },
            { text: '无界面与 CI', link: '/zh/agents/headless' },
        ],
    },
    {
        text: '参考',
        items: [
            { text: '工具目录', link: '/zh/reference/tools' },
            { text: '批处理脚本', link: '/zh/reference/scripts' },
            { text: '文件格式', link: '/zh/reference/file-formats' },
        ],
    },
    {
        text: '开发',
        items: [
            { text: '构建', link: '/zh/development/building' },
            { text: '测试', link: '/zh/development/testing' },
            { text: '发布', link: '/zh/development/releases' },
        ],
    },
];

const enNav: DefaultTheme.NavItem[] = [
    { text: 'Guide', link: '/en/guide/', activeMatch: '/en/guide/' },
    { text: 'Download', link: '/en/download' },
];

const zhNav: DefaultTheme.NavItem[] = [
    { text: '指南', link: '/zh/guide/', activeMatch: '/zh/guide/' },
    { text: '下载', link: '/zh/download' },
];

export default defineConfig({
    base,
    srcExclude: ['**/README.md'],
    cleanUrls: false,
    outDir: 'dist',
    lastUpdated: true,
    sitemap: { hostname: 'https://www.hissabeth.org' },

    head: [
        ['link', { rel: 'icon', href: asset('/favicon.ico'), sizes: 'any' }],
        ['link', { rel: 'icon', type: 'image/png', href: asset('/app-icon.png') }],
        ['meta', { name: 'theme-color', content: '#13203a' }],
        ['meta', { property: 'og:type', content: 'website' }],
        ['meta', { property: 'og:site_name', content: 'Hissabeth' }],
        [
            'meta',
            {
                property: 'og:image',
                content: 'https://www.hissabeth.org/screenshots/layout-en-US.png',
            },
        ],
        ['meta', { property: 'og:image:type', content: 'image/png' }],
        ['meta', { property: 'og:image:width', content: '1440' }],
        ['meta', { property: 'og:image:height', content: '900' }],
        ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ],

    locales: {
        en: {
            label: 'English',
            lang: 'en-US',
            link: '/en/',
            title: 'Hissabeth',
            titleTemplate: ':title · Hissabeth',
            description:
                'Desktop optical design for lenses and laser benches, with a Rust ray tracer, DLS optimization, tolerancing and MCP agents. Free and open source.',
            themeConfig: {
                logoLink: '/en/',
                nav: enNav,
                sidebar: enSidebar,
                outline: { level: [2, 3], label: 'On this page' },
                docFooter: { prev: 'Previous', next: 'Next' },
                lastUpdated: { text: 'Updated', formatOptions: { dateStyle: 'medium' } },
                sidebarMenuLabel: 'Menu',
                returnToTopLabel: 'Return to top',
                darkModeSwitchLabel: 'Appearance',
                lightModeSwitchTitle: 'Switch to light theme',
                darkModeSwitchTitle: 'Switch to dark theme',
                langMenuLabel: 'Change language',
                footer: {
                    message: 'Free software under the GNU GPL v3.0.',
                    copyright: 'hissabeth.org',
                },
            },
        },
        zh: {
            label: '中文',
            lang: 'zh-CN',
            link: '/zh/',
            title: 'Hissabeth',
            titleTemplate: ':title · Hissabeth',
            description:
                '面向镜头与激光实验台的桌面光学设计软件：Rust 光线追迹、DLS 优化、公差分析与 MCP 智能体。免费开源。',
            themeConfig: {
                logoLink: '/zh/',
                nav: zhNav,
                sidebar: zhSidebar,
                outline: { level: [2, 3], label: '本页目录' },
                docFooter: { prev: '上一页', next: '下一页' },
                lastUpdated: { text: '更新于', formatOptions: { dateStyle: 'medium' } },
                sidebarMenuLabel: '目录',
                returnToTopLabel: '回到顶部',
                darkModeSwitchLabel: '外观',
                lightModeSwitchTitle: '切换到浅色模式',
                darkModeSwitchTitle: '切换到深色模式',
                langMenuLabel: '切换语言',
                footer: {
                    message: '基于 GNU GPL v3.0 的自由软件。',
                    copyright: 'hissabeth.org',
                },
            },
        },
    },

    themeConfig: {
        logo: '/app-icon.png',
        siteTitle: 'Hissabeth',
        socialLinks: [{ icon: 'github', link: 'https://github.com/yihtseu/Hissabeth' }],
        search: {
            provider: 'local',
            options: {
                locales: {
                    zh: {
                        translations: {
                            button: {
                                buttonText: '搜索文档',
                                buttonAriaLabel: '搜索文档',
                            },
                            modal: {
                                noResultsText: '没有找到结果',
                                resetButtonTitle: '清除查询',
                                footer: {
                                    selectText: '选择',
                                    navigateText: '切换',
                                    closeText: '关闭',
                                },
                            },
                        },
                    },
                },
            },
        },
    },

    vite: {
        // VitePress pins its own Vite; the Tailwind plugin API is compatible, but the
        // duplicate plugin types are not assignable.
        plugins: [tailwindcss() as never],
    },
});
