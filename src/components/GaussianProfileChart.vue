<script setup lang="ts">
import { computed } from 'vue';

export interface ProfileCurve {
    label: string;
    color: string;
    dashed?: boolean;
    /** Axial samples relative to reference plane z=0 (mm), radius in mm (1/e²). */
    points: { z_rel: number; radius: number }[];
    /** Waist location relative to z=0 (mm). */
    waistOffset: number;
    /** Waist radius (mm). */
    waistRadius: number;
    /** Rayleigh range (mm). */
    rayleighRange: number;
    /** Beam radius at z=0 (mm). */
    radiusAtPlane: number;
}

const props = withDefaults(
    defineProps<{
        title: string;
        curves: ProfileCurve[];
        xLabel: string;
        yLabel: string;
        planeLabel: string;
        ariaLabel?: string;
    }>(),
    { ariaLabel: '' },
);

const W = 720;
const H = 230;
const PAD = { left: 64, right: 20, top: 26, bottom: 42 };

function fmtTick(v: number, span: number): string {
    if (!Number.isFinite(v)) return '';
    if (Math.abs(v) < span * 1e-9) return '0';
    const d = Math.min(4, Math.max(0, 1 - Math.floor(Math.log10(Math.max(span, 1e-12)))));
    return Number(v.toFixed(d)).toString();
}

const chart = computed(() => {
    const allPts = props.curves.flatMap((c) => c.points);
    if (!allPts.length) return null;
    let xMin = Infinity;
    let xMax = -Infinity;
    let yMax = 0;
    for (const p of allPts) {
        if (p.z_rel < xMin) xMin = p.z_rel;
        if (p.z_rel > xMax) xMax = p.z_rel;
        const dUm = p.radius * 2000;
        if (dUm > yMax) yMax = dUm;
    }
    if (xMax <= xMin) {
        xMin -= 1;
        xMax += 1;
    }
    const yTop = yMax > 0 ? yMax * 1.14 : 1;
    const plotW = W - PAD.left - PAD.right;
    const plotH = H - PAD.top - PAD.bottom;
    const sx = (z: number) => PAD.left + ((z - xMin) / (xMax - xMin)) * plotW;
    const sy = (dUm: number) => PAD.top + plotH - (dUm / yTop) * plotH;

    const xTicks = [0, 0.25, 0.5, 0.75, 1].map((t) => {
        const val = xMin + (xMax - xMin) * t;
        return { x: sx(val), label: fmtTick(val, xMax - xMin) };
    });
    const yTicks = [0, 0.25, 0.5, 0.75, 1].map((t) => {
        const val = yTop * t;
        return { y: sy(val), label: fmtTick(val, yTop) };
    });

    const zeroX = xMin <= 0 && xMax >= 0 ? sx(0) : null;
    const paths = props.curves.map((c) => {
        const d = c.points
            .map(
                (p, i) =>
                    `${i === 0 ? 'M' : 'L'}${sx(p.z_rel).toFixed(2)},${sy(p.radius * 2000).toFixed(2)}`,
            )
            .join(' ');
        const waistInRange = c.waistOffset >= xMin && c.waistOffset <= xMax;
        const rlLo = Math.max(xMin, c.waistOffset - c.rayleighRange);
        const rlHi = Math.min(xMax, c.waistOffset + c.rayleighRange);
        const hasRayleigh = rlHi > rlLo;
        return {
            label: c.label,
            color: c.color,
            dashed: c.dashed,
            d,
            waistX: waistInRange ? sx(c.waistOffset) : null,
            waistY: waistInRange ? sy(c.waistRadius * 2000) : null,
            planeY: zeroX !== null ? sy(c.radiusAtPlane * 2000) : null,
            rlX: hasRayleigh ? sx(rlLo) : 0,
            rlW: hasRayleigh ? Math.max(0, sx(rlHi) - sx(rlLo)) : 0,
        };
    });

    return {
        xTicks,
        yTicks,
        zeroX,
        paths,
        bottom: PAD.top + plotH,
        right: PAD.left + plotW,
    };
});
</script>

<template>
    <figure class="optics-viz">
        <figcaption class="optics-viz-head">
            <span class="optics-viz-title">{{ title }}</span>
            <span v-if="curves.length > 1" class="optics-viz-legend">
                <span v-for="c in curves" :key="c.label" class="legend-item">
                    <span
                        class="legend-swatch"
                        :style="{
                            background: c.dashed ? 'transparent' : c.color,
                            borderColor: c.color,
                        }"
                        :class="{ dashed: c.dashed }"
                    ></span>
                    {{ c.label }}
                </span>
            </span>
        </figcaption>
        <svg
            v-if="chart"
            :viewBox="`0 0 ${W} ${H}`"
            class="optics-svg"
            role="img"
            :aria-label="ariaLabel || title"
        >
            <!-- Gridlines & ticks -->
            <g class="grid-lines">
                <line
                    v-for="(t, i) in chart.xTicks"
                    :key="`gx-${i}`"
                    :x1="t.x"
                    :y1="PAD.top"
                    :x2="t.x"
                    :y2="chart.bottom"
                />
                <line
                    v-for="(t, i) in chart.yTicks"
                    :key="`gy-${i}`"
                    :x1="PAD.left"
                    :y1="t.y"
                    :x2="chart.right"
                    :y2="t.y"
                />
            </g>

            <!-- Rayleigh band for primary curve -->
            <rect
                v-if="chart.paths[0] && chart.paths[0].rlW > 0"
                :x="chart.paths[0].rlX"
                :y="PAD.top"
                :width="chart.paths[0].rlW"
                :height="chart.bottom - PAD.top"
                :fill="chart.paths[0].color"
                fill-opacity="0.08"
            />

            <!-- Reference plane (z = 0) -->
            <g v-if="chart.zeroX !== null">
                <line
                    :x1="chart.zeroX"
                    :y1="PAD.top"
                    :x2="chart.zeroX"
                    :y2="chart.bottom"
                    class="plane-line"
                />
                <text :x="chart.zeroX + 4" :y="PAD.top + 11" class="plane-label">
                    {{ planeLabel }}
                </text>
            </g>

            <!-- Curves & waist markers -->
            <g v-for="p in chart.paths" :key="p.label">
                <line
                    v-if="p.waistX !== null && p.waistY !== null"
                    :x1="p.waistX"
                    :y1="p.waistY"
                    :x2="p.waistX"
                    :y2="chart.bottom"
                    :stroke="p.color"
                    stroke-width="1"
                    stroke-dasharray="3 3"
                    opacity="0.7"
                />
                <path
                    :d="p.d"
                    fill="none"
                    :stroke="p.color"
                    stroke-width="2"
                    :stroke-dasharray="p.dashed ? '6 4' : undefined"
                />
                <circle
                    v-if="chart.zeroX !== null && p.planeY !== null"
                    :cx="chart.zeroX"
                    :cy="p.planeY"
                    r="3.2"
                    :fill="p.color"
                />
            </g>

            <!-- Axes labels -->
            <g class="axis-ticks">
                <text
                    v-for="(t, i) in chart.xTicks"
                    :key="`tx-${i}`"
                    :x="t.x"
                    :y="chart.bottom + 14"
                    text-anchor="middle"
                >
                    {{ t.label }}
                </text>
                <text
                    v-for="(t, i) in chart.yTicks"
                    :key="`ty-${i}`"
                    :x="PAD.left - 8"
                    :y="t.y + 3"
                    text-anchor="end"
                >
                    {{ t.label }}
                </text>
                <text :x="PAD.left" y="13" text-anchor="start" class="axis-title">
                    {{ yLabel }}
                </text>
                <text
                    :x="(PAD.left + chart.right) / 2"
                    :y="H - 6"
                    text-anchor="middle"
                    class="axis-title"
                >
                    {{ xLabel }}
                </text>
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
}
.legend-item {
    display: inline-flex;
    align-items: center;
    gap: 6px;
}
.legend-swatch {
    width: 14px;
    height: 2px;
    border-top: 2px solid transparent;
}
.legend-swatch.dashed {
    border-top-style: dashed;
}
.optics-svg {
    width: 100%;
    max-width: 820px;
    max-height: 265px;
    height: auto;
    display: block;
    background: var(--plot);
    border: 1px solid var(--border);
    border-radius: 8px;
}
.grid-lines line {
    stroke: var(--grid);
    stroke-width: 1;
}
.plane-line {
    stroke: var(--plot-ink);
    stroke-width: 1.25;
    opacity: 0.7;
}
.plane-label {
    font-size: 10px;
    fill: var(--muted);
}
.axis-ticks text {
    font-size: 10px;
    fill: var(--muted);
    font-variant-numeric: tabular-nums;
}
.axis-title {
    font-size: 11px;
    fill: var(--plot-ink);
    font-weight: 500;
}
</style>
