import { describe, expect, it } from 'vitest';
import { mount } from '@vue/test-utils';
import GaussianProfileChart from './GaussianProfileChart.vue';
import SpotOverlayDiagram from './SpotOverlayDiagram.vue';
import ConeMatchDiagram from './ConeMatchDiagram.vue';
import VerdictBanner from './VerdictBanner.vue';

describe('Phase 1–4 optical visualization components', () => {
    it('renders GaussianProfileChart with reference plane and dual astigmatic curves', () => {
        const wrapper = mount(GaussianProfileChart, {
            props: {
                title: 'Axial diameter',
                xLabel: 'z (mm)',
                yLabel: '2w (µm)',
                planeLabel: 'Image',
                curves: [
                    {
                        label: 'Y / Tangential',
                        color: '#2563eb',
                        points: [
                            { z_rel: -5, radius: 0.08 },
                            { z_rel: 0, radius: 0.04 },
                            { z_rel: 5, radius: 0.08 },
                        ],
                        waistOffset: 0,
                        waistRadius: 0.04,
                        rayleighRange: 2,
                        radiusAtPlane: 0.04,
                    },
                    {
                        label: 'X / Sagittal',
                        color: '#d97706',
                        dashed: true,
                        points: [
                            { z_rel: -5, radius: 0.09 },
                            { z_rel: 0, radius: 0.06 },
                            { z_rel: 5, radius: 0.07 },
                        ],
                        waistOffset: 1.5,
                        waistRadius: 0.05,
                        rayleighRange: 3,
                        radiusAtPlane: 0.06,
                    },
                ],
            },
        });
        expect(wrapper.findAll('path').length).toBe(2);
        expect(wrapper.text()).toContain('Y / Tangential');
        expect(wrapper.text()).toContain('X / Sagittal');
        expect(wrapper.text()).toContain('Image');
    });

    it('renders SpotOverlayDiagram with elliptical footprint, slit jaws, and scale bar', () => {
        const wrapper = mount(SpotOverlayDiagram, {
            props: {
                title: 'Slit spot',
                spots: [{ label: 'SFG', color: '#0d9488', rx: 0.03, ry: 0.02, cx: 0.01, cy: 0 }],
                slit: { width: 0.05, height: 10, label: '50 µm' },
            },
        });
        expect(wrapper.findAll('ellipse').length).toBe(1);
        expect(wrapper.findAll('.slit-edge').length).toBeGreaterThanOrEqual(2);
        expect(wrapper.text()).toContain('50 µm');
        expect(wrapper.find('.scale-bar text').text()).toMatch(/µm|mm/);
    });

    it('renders ConeMatchDiagram with dual-axis F/# comparison and highlights overfill', () => {
        const wrapper = mount(ConeMatchDiagram, {
            props: {
                title: 'F/# match',
                beamLabel: 'Beam',
                acceptanceLabel: 'Acceptance',
                vertexLabel: 'Slit',
                colAxis: 'Axis',
                colBeam: 'Beam',
                colAcceptance: 'Accept',
                colMatch: 'Match',
                statusLabels: {
                    underfilled: 'Narrower',
                    matched: 'Matched',
                    overfilled: 'Overfilled',
                },
                rows: [
                    {
                        axisLabel: 'In-plane',
                        beamFNumber: 6.5,
                        acceptanceFNumber: 9.7,
                        status: 'overfilled',
                    },
                    {
                        axisLabel: 'Out-of-plane',
                        beamFNumber: 12.0,
                        acceptanceFNumber: 9.7,
                        status: 'underfilled',
                    },
                ],
            },
        });
        expect(wrapper.findAll('tbody tr').length).toBe(2);
        expect(wrapper.find('.cone-overfill').text()).toBe('Overfilled');
    });

    it('renders VerdictBanner tones cleanly', () => {
        const wrapper = mount(VerdictBanner, {
            props: { tone: 'warn', summary: 'Beam f/6.5 overfills f/9.7.' },
        });
        expect(wrapper.classes()).toContain('tone-warn');
        expect(wrapper.text()).toContain('Beam f/6.5 overfills f/9.7.');
    });
});
