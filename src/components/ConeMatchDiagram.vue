<script setup lang="ts">
import { computed } from 'vue';

export interface ConeRow {
    axisLabel: string;
    beamFNumber: number;
    acceptanceFNumber: number;
    status: 'underfilled' | 'matched' | 'overfilled';
}

const props = withDefaults(
    defineProps<{
        title: string;
        rows: ConeRow[];
        beamLabel: string;
        acceptanceLabel: string;
        vertexLabel: string;
        statusLabels: { underfilled: string; matched: string; overfilled: string };
        colAxis: string;
        colBeam: string;
        colAcceptance: string;
        colMatch: string;
        ariaLabel?: string;
    }>(),
    { ariaLabel: '' },
);

const W = 460;
const ROW_H = 74;

const diagram = computed(() => {
    if (!props.rows.length) return null;
    const h = props.rows.length * ROW_H + 16;
    const maxSlope = Math.max(
        ...props.rows.flatMap((r) => [0.5 / r.beamFNumber, 0.5 / r.acceptanceFNumber]),
    );
    const maxHalf = 22;
    const scale = maxSlope > 0 ? maxHalf / maxSlope : 1;
    const xLeft = 18;
    const xVertex = W - 52;
    const lanes = props.rows.map((r, i) => {
        const cy = 44 + i * ROW_H;
        const beamH = (0.5 / r.beamFNumber) * scale;
        const accH = (0.5 / r.acceptanceFNumber) * scale;
        const beamDeg = (Math.atan(0.5 / r.beamFNumber) * 180) / Math.PI;
        const accDeg = (Math.atan(0.5 / r.acceptanceFNumber) * 180) / Math.PI;
        return {
            axisLabel: r.axisLabel,
            status: r.status,
            cy,
            beamH,
            accH,
            beamText: `f/${r.beamFNumber.toFixed(2)} · ${beamDeg.toFixed(2)}°`,
            accText: `f/${r.acceptanceFNumber.toFixed(2)} · ${accDeg.toFixed(2)}°`,
        };
    });
    return { h, xLeft, xVertex, lanes };
});
</script>

<template>
    <figure class="optics-viz">
        <figcaption class="optics-viz-head">
            <span class="optics-viz-title">{{ title }}</span>
            <span class="optics-viz-legend">
                <span class="legend-item">
                    <span class="legend-swatch solid"></span>{{ beamLabel }}
                </span>
                <span class="legend-item">
                    <span class="legend-swatch dashed"></span>{{ acceptanceLabel }}
                </span>
            </span>
        </figcaption>
        <svg
            v-if="diagram"
            :viewBox="`0 0 ${W} ${diagram.h}`"
            class="optics-svg"
            role="img"
            :aria-label="ariaLabel || title"
        >
            <g v-for="lane in diagram.lanes" :key="lane.axisLabel">
                <text :x="diagram.xLeft" :y="lane.cy - 26" class="lane-label">
                    {{ lane.axisLabel }}
                </text>
                <line
                    :x1="diagram.xLeft"
                    :y1="lane.cy"
                    :x2="W - 14"
                    :y2="lane.cy"
                    class="axis-center"
                />
                <!-- Beam convergence cone (solid accent) -->
                <polygon
                    :points="`${diagram.xLeft},${lane.cy - lane.beamH} ${diagram.xVertex},${lane.cy} ${diagram.xLeft},${lane.cy + lane.beamH}`"
                    class="cone-beam-fill"
                />
                <line
                    :x1="diagram.xLeft"
                    :y1="lane.cy - lane.beamH"
                    :x2="diagram.xVertex"
                    :y2="lane.cy"
                    class="cone-beam-edge"
                />
                <line
                    :x1="diagram.xLeft"
                    :y1="lane.cy + lane.beamH"
                    :x2="diagram.xVertex"
                    :y2="lane.cy"
                    class="cone-beam-edge"
                />
                <!-- Acceptance cone (dashed neutral) -->
                <polygon
                    :points="`${diagram.xLeft},${lane.cy - lane.accH} ${diagram.xVertex},${lane.cy} ${diagram.xLeft},${lane.cy + lane.accH}`"
                    class="cone-acc-fill"
                />
                <line
                    :x1="diagram.xLeft"
                    :y1="lane.cy - lane.accH"
                    :x2="diagram.xVertex"
                    :y2="lane.cy"
                    class="cone-acc-edge"
                />
                <line
                    :x1="diagram.xLeft"
                    :y1="lane.cy + lane.accH"
                    :x2="diagram.xVertex"
                    :y2="lane.cy"
                    class="cone-acc-edge"
                />
                <!-- Vertex plane / aperture mark -->
                <line
                    :x1="diagram.xVertex"
                    :y1="lane.cy - 14"
                    :x2="diagram.xVertex"
                    :y2="lane.cy - 4"
                    class="vertex-jaw"
                />
                <line
                    :x1="diagram.xVertex"
                    :y1="lane.cy + 4"
                    :x2="diagram.xVertex"
                    :y2="lane.cy + 14"
                    class="vertex-jaw"
                />
                <text :x="diagram.xVertex + 6" :y="lane.cy + 3" class="vertex-label">
                    {{ vertexLabel }}
                </text>
            </g>
        </svg>
        <div v-if="diagram" class="table-scroll">
            <table class="cone-table">
                <thead>
                    <tr>
                        <th scope="col">{{ colAxis }}</th>
                        <th scope="col">{{ colBeam }}</th>
                        <th scope="col">{{ colAcceptance }}</th>
                        <th scope="col">{{ colMatch }}</th>
                    </tr>
                </thead>
                <tbody>
                    <tr v-for="lane in diagram.lanes" :key="lane.axisLabel">
                        <th scope="row">{{ lane.axisLabel }}</th>
                        <td>{{ lane.beamText }}</td>
                        <td>{{ lane.accText }}</td>
                        <td :class="{ 'cone-overfill': lane.status === 'overfilled' }">
                            {{ statusLabels[lane.status] }}
                        </td>
                    </tr>
                </tbody>
            </table>
        </div>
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
    border-top: 2px solid var(--accent);
}
.legend-swatch.dashed {
    border-top-color: var(--muted);
    border-top-style: dashed;
}
.optics-svg {
    width: 100%;
    max-height: 220px;
    height: auto;
    display: block;
    background: var(--plot);
    border: 1px solid var(--border);
    border-radius: 8px;
}
.lane-label {
    font-size: 11px;
    font-weight: 600;
    fill: var(--text);
}
.axis-center {
    stroke: var(--grid);
    stroke-width: 1;
    stroke-dasharray: 3 3;
}
.cone-beam-fill {
    fill: var(--accent);
    fill-opacity: 0.14;
}
.cone-beam-edge {
    stroke: var(--accent);
    stroke-width: 1.8;
}
.cone-acc-fill {
    fill: var(--muted);
    fill-opacity: 0.08;
}
.cone-acc-edge {
    stroke: var(--muted);
    stroke-width: 1.6;
    stroke-dasharray: 4 3;
}
.vertex-jaw {
    stroke: var(--plot-ink);
    stroke-width: 2.5;
}
.vertex-label {
    font-size: 10px;
    fill: var(--muted);
}
.cone-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
}
.cone-table th,
.cone-table td {
    padding: 5px 8px;
    border-bottom: 1px solid var(--border);
    text-align: left;
}
.cone-table thead th {
    color: var(--muted);
    font-weight: 500;
}
.cone-overfill {
    color: var(--warning);
    font-weight: 600;
}
</style>
