import { defineComponent, h } from 'vue';
import {
    Activity as ReActivity,
    AlertTriangle as ReAlertTriangle,
    ArrowRotate as ReArrowRotate,
    ArrowSwapHorizontal as ReArrowSwapHorizontal,
    ArrowUp as ReArrowUp,
    Box as ReBox,
    BoxAdd as ReBoxAdd,
    Check as ReCheck,
    CheckCircle as ReCheckCircle,
    ChevronDown as ReChevronDown,
    ChevronRight as ReChevronRight,
    CloseCircle as ReCloseCircle,
    Compass as ReCompass,
    Crosshairs as ReCrosshairs,
    Download as ReDownload,
    Expand as ReExpand,
    FileText as ReFileText,
    FolderOpen as ReFolderOpen,
    Gauge as ReGauge,
    Grid3 as ReGrid3,
    History as ReHistory,
    ImagePlus as ReImagePlus,
    InfoCircle as ReInfoCircle,
    Language as ReLanguage,
    Layers as ReLayers,
    Layout as ReLayout,
    Library as ReLibrary,
    List as ReList,
    List3 as ReList3,
    Location as ReLocation,
    Maximize2 as ReMaximize2,
    MessageSquare as ReMessageSquare,
    Minus as ReMinus,
    Palette as RePalette,
    PenLine as RePenLine,
    Play as RePlay,
    Plug as RePlug,
    Plus as RePlus,
    Radio as ReRadio,
    RecordCircle as ReRecordCircle,
    Redo as ReRedo,
    Refresh as ReRefresh,
    Route as ReRoute,
    RulerPen as ReRulerPen,
    Save as ReSave,
    SaveAdd as ReSaveAdd,
    SearchZoomIn as ReSearchZoomIn,
    SearchZoomOut as ReSearchZoomOut,
    Settings2 as ReSettings2,
    ShieldAlert as ReShieldAlert,
    Shuffle as ReShuffle,
    SidebarBottom as ReSidebarBottom,
    SidebarLeft as ReSidebarLeft,
    SidebarRight as ReSidebarRight,
    SliderHorizontal as ReSliderHorizontal,
    Sparkles as ReSparkles,
    Stop as ReStop,
    Target as ReTarget,
    ThreeDCube as ReThreeDCube,
    Trash2 as ReTrash2,
    Undo as ReUndo,
    WavePulse as ReWavePulse,
    X as ReX,
    type IconComponent,
} from 'reicon-vue';

/**
 * Enforces the design-system icon specification across the entire application:
 * - Icon library: Reicon (Outline weight)
 * - Icon glyph size: 18px
 * - Stroke width: 1.5px
 * - Outer container: 24px × 24px transparent frame (.reicon-frame)
 */
function wrapReicon(displayName: string, icon: IconComponent) {
    return defineComponent({
        name: `Reicon${displayName}`,
        inheritAttrs: false,
        props: {
            size: { type: [Number, String], default: 18 },
            strokeWidth: { type: [Number, String], default: 1.5 },
            color: { type: String, default: undefined },
        },
        setup(props, { attrs }) {
            return () => {
                const { class: userClass, style: userStyle, ...restAttrs } = attrs;
                return h(
                    'span',
                    {
                        class: ['reicon-frame', userClass],
                        style: userStyle,
                        ...restAttrs,
                    },
                    [
                        h(icon, {
                            size: 18,
                            strokeWidth: 1.5,
                            weight: 'Outline',
                            color: props.color,
                            'aria-hidden': 'true',
                        }),
                    ],
                );
            };
        },
    });
}

export const Activity = wrapReicon('Activity', ReActivity);
export const AlertTriangle = wrapReicon('AlertTriangle', ReAlertTriangle);
export const ArrowUp = wrapReicon('ArrowUp', ReArrowUp);
export const Box = wrapReicon('Box', ReBox);
export const Boxes = wrapReicon('Boxes', ReThreeDCube);
export const Check = wrapReicon('Check', ReCheck);
export const CheckCircle2 = wrapReicon('CheckCircle2', ReCheckCircle);
export const ChevronDown = wrapReicon('ChevronDown', ReChevronDown);
export const ChevronRight = wrapReicon('ChevronRight', ReChevronRight);
export const CircleCheck = wrapReicon('CircleCheck', ReCheckCircle);
export const CircleDot = wrapReicon('CircleDot', ReRecordCircle);
export const CircleX = wrapReicon('CircleX', ReCloseCircle);
export const Compass = wrapReicon('Compass', ReCompass);
export const Crosshair = wrapReicon('Crosshair', ReCrosshairs);
export const Dice5 = wrapReicon('Dice5', ReShuffle);
export const Download = wrapReicon('Download', ReDownload);
export const Expand = wrapReicon('Expand', ReExpand);
export const FileText = wrapReicon('FileText', ReFileText);
export const FolderOpen = wrapReicon('FolderOpen', ReFolderOpen);
export const Gauge = wrapReicon('Gauge', ReGauge);
export const GitCompare = wrapReicon('GitCompare', ReArrowSwapHorizontal);
export const Grid3x3 = wrapReicon('Grid3x3', ReGrid3);
export const History = wrapReicon('History', ReHistory);
export const ImagePlus = wrapReicon('ImagePlus', ReImagePlus);
export const Info = wrapReicon('Info', ReInfoCircle);
export const Languages = wrapReicon('Languages', ReLanguage);
export const Layers = wrapReicon('Layers', ReLayers);
export const Library = wrapReicon('Library', ReLibrary);
export const List = wrapReicon('List', ReList);
export const ListOrdered = wrapReicon('ListOrdered', ReList3);
export const LocateFixed = wrapReicon('LocateFixed', ReLocation);
export const Maximize2 = wrapReicon('Maximize2', ReMaximize2);
export const MessageSquare = wrapReicon('MessageSquare', ReMessageSquare);
export const Minus = wrapReicon('Minus', ReMinus);
export const PackagePlus = wrapReicon('PackagePlus', ReBoxAdd);
export const Palette = wrapReicon('Palette', RePalette);
export const PanelBottom = wrapReicon('PanelBottom', ReSidebarBottom);
export const PanelLeft = wrapReicon('PanelLeft', ReSidebarLeft);
export const PanelRightClose = wrapReicon('PanelRightClose', ReSidebarRight);
export const PanelsTopLeft = wrapReicon('PanelsTopLeft', ReLayout);
export const PenLine = wrapReicon('PenLine', RePenLine);
export const PencilRuler = wrapReicon('PencilRuler', ReRulerPen);
export const Play = wrapReicon('Play', RePlay);
export const Plug = wrapReicon('Plug', RePlug);
export const Plus = wrapReicon('Plus', RePlus);
export const Radio = wrapReicon('Radio', ReRadio);
export const Redo2 = wrapReicon('Redo2', ReRedo);
export const RefreshCw = wrapReicon('RefreshCw', ReRefresh);
export const RotateCcw = wrapReicon('RotateCcw', ReArrowRotate);
export const Route = wrapReicon('Route', ReRoute);
export const Save = wrapReicon('Save', ReSave);
export const SaveAll = wrapReicon('SaveAll', ReSaveAdd);
export const Settings2 = wrapReicon('Settings2', ReSettings2);
export const ShieldAlert = wrapReicon('ShieldAlert', ReShieldAlert);
export const SlidersHorizontal = wrapReicon('SlidersHorizontal', ReSliderHorizontal);
export const Sparkles = wrapReicon('Sparkles', ReSparkles);
export const Square = wrapReicon('Square', ReStop);
export const Target = wrapReicon('Target', ReTarget);
export const Trash2 = wrapReicon('Trash2', ReTrash2);
export const Undo2 = wrapReicon('Undo2', ReUndo);
export const Waves = wrapReicon('Waves', ReWavePulse);
export const X = wrapReicon('X', ReX);
export const ZoomIn = wrapReicon('ZoomIn', ReSearchZoomIn);
export const ZoomOut = wrapReicon('ZoomOut', ReSearchZoomOut);
