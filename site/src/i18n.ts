export type Locale = 'en-US' | 'zh-CN';

const en = {
    title: 'Hissabeth — optical design workbench',
    description:
        'Desktop optical design for lenses and laser benches, with a Rust ray tracer, DLS optimization, tolerancing and MCP agents. Free and open source.',
    navFeatures: 'Features',
    navAgents: 'Agents',
    navDownload: 'Download',
    switchLocale: '中文',
    switchLocaleLabel: '切换到中文',
    heroTitle: 'Design lenses and laser benches on your desktop.',
    heroBody:
        'Hissabeth traces, analyzes, optimizes and tolerances optical systems with a native Rust engine. You and your coding agent edit the same project.',
    heroDownload: 'Download',
    heroSource: 'Source on GitHub',
    traceCaption:
        'A double Gauss, 100 mm f/2, traced in your browser at F, d and C. Drag across the drawing or use the slider to change the field.',
    traceField: 'Field angle',
    traceImage: 'Image height',
    featureLayoutTitle: 'See the system you are editing',
    featureLayoutBody:
        'Edit the prescription and the layout, spot diagrams, MTF and fans update from the current revision. Spherical, aspheric, toroidal and Zernike surfaces, coordinate breaks, AGF glass catalogs and multiple configurations are built in.',
    featureSpotTitle: 'Analysis you can trust',
    featureSpotBody:
        'First-order data, ray and OPD fans, field curvature, wavefront, FFT and Huygens PSF and MTF, Zernike fits, Gaussian beams and fiber coupling. Every result names the revision it was computed from.',
    featureBenchTitle: 'Build the bench around the lens',
    featureBenchBody:
        'Lay out splitters, mirrors, lens groups and detectors on a table in 2D or 3D. Hissabeth follows every branch, reports the power that reaches each detector, and exports the assembly.',
    featureOptimizeTitle: 'Optimize, then check the tolerances',
    featureOptimizeBody:
        'Damped least squares optimization over the variables and merit operands you choose, sensitivity ranking, and seeded Monte Carlo trials with autofocus compensation.',
    agentsTitle: 'Your agent works on the same project',
    agentsBody:
        'Talk to Codex or Claude Code inside the app, or connect any MCP client. Agents read the system, run analyses and propose changes, and revision checks stop an agent from overwriting an edit you just made.',
    agentsItem1: 'Ask for an analysis in plain language and get the numbers with units.',
    agentsItem2: 'Let an agent run an optimization and review the diff before you keep it.',
    agentsItem3: 'Script benches and analyses headless from the command line.',
    downloadTitle: 'Download Hissabeth',
    downloadBody: 'Free, open source under GPL-3.0. Windows, macOS and Linux.',
    downloadLoading: 'Checking the latest release…',
    downloadFor: 'Download for {os}',
    downloadVersion: 'Version {version}, released {date}',
    downloadOther: 'All downloads',
    downloadNoneLink: 'Build from source',
    downloadError: 'Could not reach GitHub. Open the releases page to download.',
    downloadReleases: 'Releases on GitHub',
    osWindows: 'Windows',
    osMac: 'macOS',
    osLinux: 'Linux',
    assetMsi: 'Windows installer (x64, .msi)',
    assetExe: 'Windows setup (x64, .exe)',
    assetDmgArm: 'macOS, Apple silicon (.dmg)',
    assetDmgIntel: 'macOS, Intel (.dmg)',
    assetAppImage: 'Linux AppImage (x64)',
    assetDeb: 'Debian and Ubuntu (x64, .deb)',
    assetRpm: 'Fedora and openSUSE (x64, .rpm)',
    unsignedTitle: 'Opening an unsigned build',
    unsignedBody:
        'Installers are not code signed yet, so your system will warn you the first time you open Hissabeth.',
    unsignedWindows:
        'Windows: when SmartScreen says it protected your PC, choose More info, then Run anyway.',
    unsignedMac:
        'macOS: open the app once, then go to System Settings › Privacy & Security and choose Open Anyway.',
    unsignedLinux: 'Linux: make the AppImage executable with chmod +x, then run it.',
    footerLicense: 'Hissabeth is free software under the GNU GPL v3.0.',
    footerSource: 'Source code',
    footerIssues: 'Report an issue',
};

const zh: typeof en = {
    title: 'Hissabeth — 光学设计工作台',
    description:
        '面向镜头与激光实验台的桌面光学设计软件：Rust 光线追迹、DLS 优化、公差分析与 MCP 智能体。免费开源。',
    navFeatures: '功能',
    navAgents: '智能体',
    navDownload: '下载',
    switchLocale: 'English',
    switchLocaleLabel: 'Switch to English',
    heroTitle: '在桌面上设计\n镜头与激光实验台。',
    heroBody:
        'Hissabeth 用原生 Rust 引擎完成光学系统的追迹、分析、优化和公差分析。你和编程智能体编辑的是同一个项目。',
    heroDownload: '下载',
    heroSource: 'GitHub 源码',
    traceCaption:
        '100 mm f/2 双高斯镜头，在浏览器中以 F、d、C 三条谱线实时追迹。在图上拖动或拖动滑块以改变视场。',
    traceField: '视场角',
    traceImage: '像高',
    featureLayoutTitle: '所见即所编',
    featureLayoutBody:
        '修改处方后，光路布局、点列图、MTF 和像差曲线都按当前修订重新计算。内置球面、非球面、复曲面与 Zernike 面型、坐标断点、AGF 玻璃库和多重结构。',
    featureSpotTitle: '可以信赖的分析',
    featureSpotBody:
        '一阶参数、光线与 OPD 像差曲线、场曲、波前、FFT 与惠更斯 PSF/MTF、Zernike 拟合、高斯光束与光纤耦合。每个结果都标明它所依据的修订版本。',
    featureBenchTitle: '围绕镜头搭建实验台',
    featureBenchBody:
        '在二维或三维台面上摆放分光镜、反射镜、透镜组和探测器。Hissabeth 追踪每一条支路，给出到达每个探测器的功率，并可导出装配图。',
    featureOptimizeTitle: '先优化，再查公差',
    featureOptimizeBody:
        '按你选定的变量与评价函数操作数做阻尼最小二乘优化，给出灵敏度排序，并支持带自动对焦补偿、可复现种子的蒙特卡洛公差分析。',
    agentsTitle: '智能体与你共用一个项目',
    agentsBody:
        '在应用内与 Codex 或 Claude Code 对话，或接入任意 MCP 客户端。智能体可以读取系统、运行分析并提出修改；修订检查会阻止它覆盖你刚做的编辑。',
    agentsItem1: '用自然语言要一个分析，拿到带单位的数字。',
    agentsItem2: '让智能体跑一轮优化，先看差异再决定是否保留。',
    agentsItem3: '在命令行中无界面地批量运行实验台和分析脚本。',
    downloadTitle: '下载 Hissabeth',
    downloadBody: '免费，基于 GPL-3.0 开源。支持 Windows、macOS 和 Linux。',
    downloadLoading: '正在查询最新版本…',
    downloadFor: '下载 {os} 版',
    downloadVersion: '版本 {version}，发布于 {date}',
    downloadOther: '全部下载',
    downloadNoneLink: '从源码构建',
    downloadError: '无法连接 GitHub。请打开发布页下载。',
    downloadReleases: 'GitHub 发布页',
    osWindows: 'Windows',
    osMac: 'macOS',
    osLinux: 'Linux',
    assetMsi: 'Windows 安装包（x64，.msi）',
    assetExe: 'Windows 安装程序（x64，.exe）',
    assetDmgArm: 'macOS，Apple 芯片（.dmg）',
    assetDmgIntel: 'macOS，Intel 芯片（.dmg）',
    assetAppImage: 'Linux AppImage（x64）',
    assetDeb: 'Debian 与 Ubuntu（x64，.deb）',
    assetRpm: 'Fedora 与 openSUSE（x64，.rpm）',
    unsignedTitle: '打开未签名的安装包',
    unsignedBody: '安装包目前还没有代码签名，首次打开时系统会给出警告。',
    unsignedWindows:
        'Windows：SmartScreen 提示“已保护你的电脑”时，点击“更多信息”，再点击“仍要运行”。',
    unsignedMac: 'macOS：先尝试打开一次，然后在“系统设置 › 隐私与安全性”中点击“仍要打开”。',
    unsignedLinux: 'Linux：用 chmod +x 赋予 AppImage 可执行权限后运行。',
    footerLicense: 'Hissabeth 是基于 GNU GPL v3.0 的自由软件。',
    footerSource: '源代码',
    footerIssues: '反馈问题',
};

export type Key = keyof typeof en;
export const MESSAGES: Record<Locale, typeof en> = { 'en-US': en, 'zh-CN': zh };

const STORAGE_KEY = 'hissabeth.site.locale';

/** The saved choice, else the first browser language we have, else English. */
export function initialLocale(): Locale {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === 'en-US' || saved === 'zh-CN') return saved;
    for (const language of navigator.languages ?? [navigator.language]) {
        if (language.toLowerCase().startsWith('zh')) return 'zh-CN';
        if (language.toLowerCase().startsWith('en')) return 'en-US';
    }
    return 'en-US';
}

export function saveLocale(locale: Locale): void {
    localStorage.setItem(STORAGE_KEY, locale);
}

export function format(text: string, values: Record<string, string>): string {
    return text.replace(/\{(\w+)\}/g, (_, name: string) => values[name] ?? '');
}
