<script setup lang="ts">
import { computed } from 'vue';

export interface SpotEllipse {
    label: string;
    color: string;
    /** Semi-axis along horizontal display axis (mm). */
    rx: number;
    /** Semi-axis along vertical display axis (mm). */
    ry: number;
    /** Center offset [x, y] (mm). */
    cx?: number;
    cy?: number;
    dashed?: boolean;
    fillOpacity?: number;
}

export interface SlitWindow {
    /** Full width along horizontal axis (mm). */
    width: number;
    /** Full height along vertical axis (mm); omit or pass very large for infinite slit. */
    height?: number;
    label?: string;
}

const props = withDefaults(
    defineProps<{
        title: string;
        spots: SpotEllipse[];
        slit?: SlitWindow;
        xAxisLabel?: string;
        yAxisLabel?: string;
        ariaLabel?: string;
    }>(),
    { slit: undefined, xAxisLabel: 'X', yAxisLabel: 'Y', ariaLabel: '' },
);

const W = 440;
const H = 250;

const scene = computed(() => {
    if (!props.spots.length && !props.slit) return null;
    let maxX = 0;
    let maxY = 0;
    for (const s of props.spots) {
        maxX = Math.max(maxX, Math.abs(s.cx ?? 0) + s.rx);
        maxY = Math.max(maxY, Math.abs(s.cy ?? 0) + s.ry);
    }
    if (props.slit) {
        maxX = Math.max(maxX, props.slit.width / 2);
        if (props.slit.height && props.slit.height < maxX * 20) {
            maxY = Math.max(maxY, props.slit.height / 2);
        }
    }
    if (maxX <= 0) maxX = 1;
    if (maxY <= 0) maxY = maxX;

    const scale = Math.min((W / 2 - 28) / maxX, (H / 2 - 36) / maxY);
    const cx0 = W / 2;
    const cy0 = H / 2;

    // Nice 1/2/5 * 10^n scale bar in micrometres (or mm when >= 1000 µm).
    const maxBarPx = 80;
    const maxBarUm = (maxBarPx / scale) * 1000;
    const mag = 10 ** Math.floor(Math.log10(Math.max(maxBarUm, 1e-6)));
    const barUm = ([5, 2, 1].find((m) => m * mag <= maxBarUm) ?? 1) * mag;
    const barPx = (barUm / 1000) * scale;
    const barLabel =
        barUm >= 1000
            ? `${Number((barUm / 1000).toFixed(2))} mm`
            : `${Number(barUm.toFixed(barUm < 1 ? 2 : 0))} µm`;

    const ellipses = props.spots.map((s) => ({
        label: s.label,
        color: s.color,
        dashed: s.dashed,
        fillOpacity: s.fillOpacity,
        px: cx0 + (s.cx ?? 0) * scale,
        py: cy0 - (s.cy ?? 0) * scale,
        prx: Math.max(0.8, s.rx * scale),
        pry: Math.max(0.8, s.ry * scale),
    }));

    const slitRect = props.slit
        ? {
              halfW: (props.slit.width / 2) * scale,
              halfH:
                  props.slit.height && props.slit.height * scale < H - 44
                      ? (props.slit.height / 2) * scale
                      : null,
              label: props.slit.label,
          }
        : null;

    return {
        cx0,
        cy0,
        ellipses,
        slitRect,
        barPx,
        barLabel,
    };
});
</script>

<template>
    <figure class="optics-viz">
        <figcaption class="optics-viz-head">
            <span class="optics-viz-title">{{ title }}</span>
            <span class="optics-viz-legend">
                <span v-for="s in spots" :key="s.label" class="legend-item">
                    <span
                        class="legend-swatch"
                        :style="{
                            background: s.dashed ? 'transparent' : s.color,
                            borderColor: s.color,
                        }"
                        :class="{ dashed: s.dashed }"
                    ></span>
                    {{ s.label }}
                </span>
            </span>
        </figcaption>
        <svg
            v-if="scene"
            :viewBox="`0 0 ${W} ${H}`"
            class="optics-svg"
            role="img"
            :aria-label="ariaLabel || title"
        >
            <!-- Slit jaws mask if provided -->
            <g v-if="scene.slitRect" class="slit-jaws">
                <rect
                    x="0"
                    y="24"
                    :width="Math.max(0, scene.cx0 - scene.slitRect.halfW)"
                    :height="H - 52"
                />
                <rect
                    :x="scene.cx0 + scene.slitRect.halfW"
                    y="24"
                    :width="Math.max(0, W - scene.cx0 - scene.slitRect.halfW)"
                    :height="H - 52"
                />
                <line
                    :x1="scene.cx0 - scene.slitRect.halfW"
                    y1="24"
                    :x2="scene.cx0 - scene.slitRect.halfW"
                    :y2="H - 28"
                    class="slit-edge"
                />
                <line
                    :x1="scene.cx0 + scene.slitRect.halfW"
                    y1="24"
                    :x2="scene.cx0 + scene.slitRect.halfW"
                    :y2="H - 28"
                    class="slit-edge"
                />
                <rect
                    v-if="scene.slitRect.halfH !== null"
                    :x="scene.cx0 - scene.slitRect.halfW"
                    :y="scene.cy0 - scene.slitRect.halfH"
                    :width="scene.slitRect.halfW * 2"
                    :height="scene.slitRect.halfH * 2"
                    fill="none"
                    class="slit-edge"
                />
                <text
                    v-if="scene.slitRect.label"
                    :x="scene.cx0"
                    y="15"
                    text-anchor="middle"
                    class="axis-label"
                >
                    {{ scene.slitRect.label }}
                </text>
            </g>

            <!-- Crosshairs -->
            <line x1="12" :y1="scene.cy0" :x2="W - 12" :y2="scene.cy0" class="crosshair" />
            <line :x1="scene.cx0" y1="24" :x2="scene.cx0" :y2="H - 28" class="crosshair" />
            <text :x="W - 12" :y="scene.cy0 + 13" text-anchor="end" class="axis-label">
                {{ xAxisLabel }}
            </text>
            <text :x="scene.cx0 + 6" y="34" text-anchor="start" class="axis-label">
                {{ yAxisLabel }}
            </text>

            <!-- 1/e² spot ellipses -->
            <g v-for="e in scene.ellipses" :key="e.label">
                <ellipse
                    :cx="e.px"
                    :cy="e.py"
                    :rx="e.prx"
                    :ry="e.pry"
                    :fill="e.color"
                    :fill-opacity="e.fillOpacity ?? 0.08"
                    :stroke="e.color"
                    stroke-width="1.8"
                    :stroke-dasharray="e.dashed ? '5 3' : undefined"
                />
                <circle :cx="e.px" :cy="e.py" r="2.2" :fill="e.color" />
            </g>

            <!-- Scale bar -->
            <g class="scale-bar">
                <line :x1="W - 14 - scene.barPx" :y1="H - 12" :x2="W - 14" :y2="H - 12" />
                <text :x="W - 14" :y="H - 18" text-anchor="end">{{ scene.barLabel }}</text>
            </g>
        </svg>
    </figure>
</template>

<style scoped>
.optics-viz {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
}
.optics-viz-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
}
.optics-viz-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
}
.optics-viz-legend {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 11px;
    color: var(--muted);
    flex-wrap: wrap;
}
.legend-item {
    display: inline-flex;
    align-items: center;
    gap: 6px;
}
.legend-swatch {
    width: 12px;
    height: 2px;
    border-top: 2px solid transparent;
}
.legend-swatch.dashed {
    border-top-style: dashed;
}
.optics-svg {
    width: 100%;
    max-height: 260px;
    height: auto;
    display: block;
    background: var(--plot);
    border: 1px solid var(--border);
    border-radius: 8px;
}
.crosshair {
    stroke: var(--grid);
    stroke-width: 1;
    stroke-dasharray: 3 3;
}
.slit-jaws rect {
    fill: var(--overlay);
    fill-opacity: 0.55;
}
.slit-edge {
    stroke: var(--muted);
    stroke-width: 1.2;
}
.axis-label {
    font-size: 10px;
    fill: var(--muted);
}
.scale-bar line {
    stroke: var(--plot-ink);
    stroke-width: 2;
}
.scale-bar text {
    font-size: 10px;
    fill: var(--muted);
    font-variant-numeric: tabular-nums;
}
</style>
