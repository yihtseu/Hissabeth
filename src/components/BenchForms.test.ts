import { describe, expect, it } from 'vitest';
import { mount } from '@vue/test-utils';
import { reactive } from 'vue';
import { i18n } from '../i18n';
import type { Bench } from '../bench';
import { bench, element } from '../benchForms.fixture';
import BenchCollections from './BenchCollections.vue';
import BenchElementForms from './BenchElementForms.vue';

i18n.global.locale.value = 'en-US';

describe('BenchElementForms', () => {
    it('shows substrate and phase only on transmissive kinds and regions on mirrors', () => {
        const b = reactive(bench()) as Bench;
        const mirror = mount(BenchElementForms, { props: { bench: b, element: b.elements[0]! } });
        expect(mirror.find('[data-form="substrate"]').exists()).toBe(false);
        expect(mirror.find('[data-form="regions"]').exists()).toBe(true);
        const lens = reactive(element('L', 'lens'));
        const form = mount(BenchElementForms, { props: { bench: b, element: lens } });
        expect(form.find('[data-form="substrate"]').exists()).toBe(true);
        expect(form.find('[data-form="phase"]').exists()).toBe(true);
        expect(form.find('[data-form="regions"]').exists()).toBe(false);
    });

    it('edits a substrate and emits a change per edit', async () => {
        const b = reactive(bench()) as Bench;
        const splitter = reactive(element('BS', 'splitter'));
        const form = mount(BenchElementForms, { props: { bench: b, element: splitter } });
        await form.find('[data-form="substrate"] input[type="checkbox"]').setValue(true);
        expect(splitter.substrate).toMatchObject({ material: 'N-BK7', coated_face: 'front' });
        await form.find('[data-form="substrate"] select').setValue('back');
        expect(splitter.substrate!.coated_face).toBe('back');
        await form.find('[data-form="substrate"] input[type="text"]').setValue('F_SILICA');
        expect(splitter.substrate!.material).toBe('F_SILICA');
        expect(form.emitted('change')).toHaveLength(3);
    });

    it('adds a mirror region and gives it a facet normal', async () => {
        const b = reactive(bench()) as Bench;
        const mirror = b.elements[0]!;
        const form = mount(BenchElementForms, { props: { bench: b, element: mirror } });
        const buttons = form.findAll('[data-form="regions"] > button');
        const add = buttons[buttons.length - 1]!;
        await add.trigger('click');
        expect(mirror.regions).toHaveLength(1);
        await form.find('[data-region="r1"] input[type="checkbox"]').setValue(true);
        expect(mirror.regions![0]!.normal).toEqual([1, 0, 0]);
    });

    it('declares splitter phases and flags a non-passive pair', async () => {
        const b = reactive(bench()) as Bench;
        const lens = reactive(element('L', 'lens'));
        const plain = mount(BenchElementForms, { props: { bench: b, element: lens } });
        expect(plain.find('[data-form="splitter-phase"]').exists()).toBe(false);
        const splitter = reactive({
            ...element('BS', 'splitter'),
            reflectance: 0.5,
            transmittance: 0.5,
        });
        const form = mount(BenchElementForms, { props: { bench: b, element: splitter } });
        const toggle = form.find('[data-form="splitter-phase"] input[type="checkbox"]');
        await toggle.setValue(true);
        expect(splitter.splitter_phase).toEqual({ reflected_rad: Math.PI / 2, transmitted_rad: 0 });
        expect(form.find('[data-passive]').exists()).toBe(false);
        const [reflected, transmitted] = form.findAll(
            '[data-form="splitter-phase"] input[type="number"]',
        );
        await reflected!.setValue('0');
        expect(splitter.splitter_phase!.reflected_rad).toBe(0);
        expect(form.find('[data-passive]').exists()).toBe(true);
        await transmitted!.setValue('-1.5707963267948966');
        expect(splitter.splitter_phase!.transmitted_rad).toBe(-Math.PI / 2);
        expect(form.find('[data-passive]').exists()).toBe(false);
        expect(form.emitted('change')).toHaveLength(3);
        await toggle.setValue(false);
        expect(splitter.splitter_phase).toBeUndefined();
        expect(form.find('[data-form="splitter-phase"] input[type="number"]').exists()).toBe(false);
        expect(form.emitted('change')).toHaveLength(4);
        // Undeclared, the symmetric phases plus a π/2 plate are not passive either.
        splitter.splitter_phase = undefined;
        splitter.phase = { radians: Math.PI / 2, at_wavelength_nm: 633 };
        await form.vm.$nextTick();
        expect(form.find('[data-passive]').exists()).toBe(true);
    });

    it('refuses a phase unit the value cannot be stated in', async () => {
        const b = reactive(bench()) as Bench;
        const lens = reactive(element('L', 'lens'));
        lens.phase = { radians: 800_000, at_wavelength_nm: 633 };
        const form = mount(BenchElementForms, { props: { bench: b, element: lens } });
        const select = form.find('[data-form="phase"] select');
        expect(select.find('option[value="waves"]').attributes('disabled')).toBeDefined();
        await select.setValue('waves');
        expect(lens.phase).toEqual({ radians: 800_000, at_wavelength_nm: 633 });
        expect((select.element as HTMLSelectElement).value).toBe('radians');
        expect(form.emitted('change')).toBeUndefined();
    });
});

describe('BenchCollections', () => {
    it('lists every collection and adds and removes entries', async () => {
        const b = reactive(bench()) as Bench;
        const form = mount(BenchCollections, { props: { bench: b } });
        expect(
            form.findAll('[data-collection]').map((d) => d.attributes('data-collection')),
        ).toEqual([
            'layers',
            'periscopes',
            'zones',
            'stages',
            'branches',
            'folds',
            'assertions',
            'relays',
            'annotations',
        ]);
        await form.find('[data-add="zones"]').trigger('click');
        expect(b.zones).toHaveLength(1);
        await form.find('[data-collection="zones"] select').setValue('polygon');
        expect(b.zones![0]!.polygon_mm).toHaveLength(4);
        const points = form.find('[data-collection="zones"] input[placeholder="x, y; x, y; …"]');
        await points.setValue('0, 0; 10, 0; 10, 10');
        await points.trigger('change');
        expect(b.zones![0]!.polygon_mm).toEqual([
            [0, 0],
            [10, 0],
            [10, 10],
        ]);
        await form.find('[data-collection="zones"] .bench-form-item > button').trigger('click');
        expect(b.zones).toBeUndefined();
        expect(form.emitted('change')!.length).toBeGreaterThanOrEqual(4);
    });

    it('switches an assertion to dispersion with a band and quantity', async () => {
        const b = reactive(bench()) as Bench;
        const form = mount(BenchCollections, { props: { bench: b } });
        expect(form.find('[data-add="assertions"]').attributes('disabled')).toBeDefined();
        await form.find('[data-add="branches"]').trigger('click');
        await form.find('[data-add="assertions"]').trigger('click');
        // One branch: only parity is on offer, and the branch cannot be removed.
        const dispersion = form.find('[data-collection="assertions"] option[value="dispersion"]');
        expect(dispersion.attributes('disabled')).toBeDefined();
        const removeBranch = form.find('[data-collection="branches"] .bench-form-item > button');
        expect(removeBranch.attributes('disabled')).toBeDefined();
        expect(removeBranch.attributes('title')).toBe('Used by A1');
        await form.find('[data-add="branches"]').trigger('click');
        await form.find('[data-collection="assertions"] select').setValue('dispersion');
        expect(
            form.findAll('[data-collection="assertions"] option').map((o) => o.text()),
        ).toContain('fs');
        expect(b.assertions![0]).toMatchObject({
            kind: 'dispersion',
            branches: ['B1', 'B2'],
            band_nm: [600, 700],
            quantity: 'group_delay',
            unit: 'fs',
        });
    });

    it('refuses a duplicate id and restores the field', async () => {
        const b = reactive(bench()) as Bench;
        const form = mount(BenchCollections, { props: { bench: b } });
        await form.find('[data-add="layers"]').trigger('click');
        await form.find('[data-add="layers"]').trigger('click');
        const input = form.findAll('[data-collection="layers"] input[type="text"]')[1]!;
        await input.setValue('H1');
        expect(b.layers![1]!.id).toBe('H2');
        expect((input.element as HTMLInputElement).value).toBe('H2');
        await input.setValue('deck');
        expect(b.layers![1]!.id).toBe('deck');
    });

    it('offers branch annotation targets only when the bench has branches', async () => {
        const b = reactive(bench()) as Bench;
        const form = mount(BenchCollections, { props: { bench: b } });
        await form.find('[data-add="annotations"]').trigger('click');
        const option = () => form.find('[data-collection="annotations"] option[value="branch"]');
        expect(option().attributes('disabled')).toBeDefined();
        await form.find('[data-add="branches"]').trigger('click');
        expect(option().attributes('disabled')).toBeUndefined();
    });

    it('caps relay checks and keeps periscope pairs valid', async () => {
        const b = reactive(bench()) as Bench;
        const form = mount(BenchCollections, { props: { bench: b } });
        await form.find('[data-add="branches"]').trigger('click');
        await form.find('[data-add="relays"]').trigger('click');
        const addCheck = () =>
            form
                .findAll('[data-collection="relays"] button')
                .find((button) => button.text().includes('Add check'))!;
        // The button stays enabled until the next render, so plain clicks suffice.
        for (let i = 1; i < 8; i++) (addCheck().element as HTMLButtonElement).click();
        await form.vm.$nextTick();
        expect(b.relays![0]!.checks).toHaveLength(8);
        expect(addCheck().attributes('disabled')).toBeDefined();

        await form.find('[data-add="periscopes"]').trigger('click');
        expect(form.findAll('[data-collection="periscopes"] option').map((o) => o.text())).toEqual([
            'M1 → M2',
        ]);
    });

    it('moves layer members with the layer height', async () => {
        const b = reactive(bench()) as Bench;
        const form = mount(BenchCollections, { props: { bench: b } });
        await form.find('[data-add="layers"]').trigger('click');
        b.elements[0]!.layer = 'H1';
        const height = form.find(
            '[data-collection="layers"] input[inputmode], [data-collection="layers"] input[type="number"]',
        );
        await height.setValue('60');
        await height.trigger('change');
        expect(b.layers![0]!.height_mm).toBe(60);
        expect(b.elements[0]!.position[2]).toBe(60);
    });

    it('restores the member list rather than empty a stage', async () => {
        const b = reactive(bench()) as Bench;
        const form = mount(BenchCollections, { props: { bench: b } });
        await form.find('[data-add="stages"]').trigger('click');
        const members = form.findAll('[data-collection="stages"] input[type="text"]')[1]!;
        await members.setValue('');
        expect(b.stages![0]!.members).toEqual(['M1']);
        expect((members.element as HTMLInputElement).value).toBe('M1');
    });
});
