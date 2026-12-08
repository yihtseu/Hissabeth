import { computed } from 'vue';
import { useData } from 'vitepress';

export type Locale = 'en-US' | 'zh-CN';

const en = {
    heroTitle: 'Design lenses and laser benches on your desktop.',
    traceCaption:
        'A double Gauss, 100 mm f/2, traced in your browser at F, d and C, with F and C indices approximated from nd and Vd. Drag across the drawing or use the slider to change the field.',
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
    ctaDownload: 'Download',
    ctaWeb: 'Open the web version',
    downloadTitle: 'Download Hissabeth',
    downloadLoading: 'Checking the latest release…',
    downloadFallback: 'Browse releases on GitHub',
    downloadPmTitle: 'Package managers',
    downloadDirectTitle: 'Direct download',
    downloadRecommended: 'Recommended',
    downloadGet: 'Download',
    copyCommand: 'Copy',
    copiedCommand: 'Copied',
    downloadArchArm: 'Apple silicon',
    downloadArchIntel: 'Intel (x64)',
    downloadWebTitle: 'Web version',
    downloadWebBody:
        'Run Hissabeth in the browser at bench.hissabeth.org, without installing anything. The optical engine runs locally in WebAssembly; projects and imported glass catalogs stay in the browser. Install it from the browser menu to use it offline as an app.',
    downloadWebLimits:
        'The web version has no GPU compute, MCP server, headless engine or in-app Codex and Claude Code agents.',
    downloadWebShort: 'Open the web version',
    downloadAllFiles: 'All files',
    downloadMobileTitle: 'On a phone or tablet',
    downloadMobileBody:
        'The installers are for Windows, macOS and Linux. The web version runs in this browser.',
    downloadFor: 'Download for {os}',
    downloadVersion: 'Version {version}, released {date}',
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
    assetExeShort: 'Setup (.exe)',
    assetMsiShort: 'Installer (.msi)',
    assetDmgShort: 'Disk image (.dmg)',
    assetDmgIntelShort: 'Disk image (.dmg)',
    assetAppImageShort: 'AppImage',
    assetDebShort: 'Debian package (.deb)',
    assetRpmShort: 'RPM package (.rpm)',
    unsignedTitle: 'Opening an unsigned build',
    unsignedBody:
        'Installers are not code signed yet, so your system will warn you the first time you open Hissabeth.',
    unsignedWindows:
        'Windows: when SmartScreen says it protected your PC, choose More info, then Run anyway.',
    unsignedMac:
        'macOS: open the app once, then go to System Settings › Privacy & Security and choose Open Anyway.',
    unsignedLinux: 'Linux: make the AppImage executable with chmod +x, then run it.',
};

const zh: typeof en = {
    heroTitle: '在桌面上设计\n镜头与激光实验台。',
    traceCaption:
        '100 mm f/2 双高斯镜头，在浏览器中以 F、d、C 三条谱线实时追迹，F、C 折射率由 nd 与 Vd 近似估算。在图上拖动或拖动滑块以改变视场。',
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
    ctaDownload: '下载',
    ctaWeb: '打开网页版',
    downloadTitle: '下载 Hissabeth',
    downloadLoading: '正在查询最新版本…',
    downloadFallback: '在 GitHub 上查看发布版本',
    downloadPmTitle: '包管理器',
    downloadDirectTitle: '直接下载',
    downloadRecommended: '推荐',
    downloadGet: '下载',
    copyCommand: '复制',
    copiedCommand: '已复制',
    downloadArchArm: 'Apple 芯片',
    downloadArchIntel: 'Intel（x64）',
    downloadWebTitle: '网页版',
    downloadWebBody:
        '在浏览器中打开 bench.hissabeth.org 即可使用 Hissabeth，无需安装。光学引擎以 WebAssembly 在本地运行，项目和导入的玻璃库保存在浏览器中。从浏览器菜单安装后，可作为应用离线使用。',
    downloadWebLimits:
        '网页版不提供 GPU 计算、MCP 服务、无界面引擎以及应用内的 Codex 与 Claude Code 智能体。',
    downloadWebShort: '打开网页版',
    downloadAllFiles: '全部文件',
    downloadMobileTitle: '在手机或平板上',
    downloadMobileBody: '安装包适用于 Windows、macOS 和 Linux；网页版可直接在当前浏览器中运行。',
    downloadFor: '下载 {os} 版',
    downloadVersion: '版本 {version}，发布于 {date}',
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
    assetExeShort: '安装程序（.exe）',
    assetMsiShort: '安装包（.msi）',
    assetDmgShort: '磁盘映像（.dmg）',
    assetDmgIntelShort: '磁盘映像（.dmg）',
    assetAppImageShort: 'AppImage',
    assetDebShort: 'Debian 软件包（.deb）',
    assetRpmShort: 'RPM 软件包（.rpm）',
    unsignedTitle: '打开未签名的安装包',
    unsignedBody: '安装包目前还没有代码签名，首次打开时系统会给出警告。',
    unsignedWindows:
        'Windows：SmartScreen 提示“已保护你的电脑”时，点击“更多信息”，再点击“仍要运行”。',
    unsignedMac: 'macOS：先尝试打开一次，然后在“系统设置 › 隐私与安全性”中点击“仍要打开”。',
    unsignedLinux: 'Linux：用 chmod +x 赋予 AppImage 可执行权限后运行。',
};

export type Key = keyof typeof en;
export const MESSAGES: Record<Locale, typeof en> = { 'en-US': en, 'zh-CN': zh };

export function useSiteI18n() {
    const { lang } = useData();
    const locale = computed<Locale>(() => (lang.value === 'zh-CN' ? 'zh-CN' : 'en-US'));
    const t = (key: Key) => MESSAGES[locale.value][key];
    return { locale, t };
}

export function format(text: string, values: Record<string, string>): string {
    return text.replace(/\{(\w+)\}/g, (_, name: string) => values[name] ?? '');
}
