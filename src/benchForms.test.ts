import { describe, expect, it } from 'vitest';
import type { BenchAssertion, BenchBranch, BenchPhasePlate, BenchStage, BenchZone } from './bench';
import { bench, element, splitBench } from './benchForms.fixture';
import {
    BENCH_COLLECTIONS,
    COLLECTION_LIMITS,
    MAX_RELAY_CHECKS,
    addEntry,
    MAX_REGIONS,
    addRegion,
    annotationTarget,
    assertionBranchChoices,
    assertionUnits,
    branchRoute,
    canSetAssertionKind,
    entryUsers,
    formatPoints,
    newEntry,
    parseIds,
    parsePoints,
    periscopePairs,
    removeEntry,
    regionBlock,
    regionUsers,
    removeRegion,
    renameEntry,
    renameRegion,
    setAnnotationTarget,
    setAssertionKind,
    setAssertionQuantity,
    setLayerHeight,
    setPeriscopePair,
    setPhase,
    setPhaseUnit,
    canSetPhaseUnit,
    PHASE_LIMITS,
    setRegionShape,
    setStageMembers,
    setSplitterPhase,
    setSubstrate,
    setZoneShape,
    splitterPassive,
    syncFoldInputs,
    uniqueId,
} from './benchForms';

describe('bench form helpers', () => {
    it('picks the smallest free numbered id', () => {
        expect(uniqueId('B', [])).toBe('B1');
        expect(uniqueId('B', ['B1', 'B3'])).toBe('B2');
    });

    it('adds an entry of every collection and drops emptied collections', () => {
        const b = bench();
        for (const collection of BENCH_COLLECTIONS) {
            // Assertions and relays need a branch to refer to.
            const keep = collection === 'assertions' || collection === 'relays';
            if (keep) addEntry(b, 'branches');
            expect(addEntry(b, collection)).toBe(0);
            removeEntry(b, collection, 0);
            expect(b[collection]).toBeUndefined();
            if (keep) removeEntry(b, 'branches', 0);
        }
    });

    it('defaults new entries to valid parts of the bench', () => {
        const b = bench();
        expect(newEntry(b, 'periscopes')).toMatchObject({ lower: 'M1', upper: 'M2' });
        const branch = newEntry(b, 'branches') as BenchBranch;
        expect(branch).toEqual({
            id: 'B1',
            from: { element: 'S', port: 'out' },
            to: { element: 'D', port: 'in' },
        });
        expect(branchRoute(b, branch)).toEqual([
            ['S', 'out'],
            ['M1', 'reflected'],
            ['M2', 'reflected'],
        ]);
        addEntry(b, 'layers');
        expect(newEntry(b, 'layers')).toMatchObject({ id: 'H2', height_mm: 100 });
        addEntry(b, 'branches');
        // One branch: only parity may compare it with itself.
        expect(newEntry(b, 'assertions')).toMatchObject({
            kind: 'parity',
            branches: ['B1', 'B1'],
            target: 0,
            unit: 'count',
        });
        expect(newEntry(b, 'relays')).toMatchObject({ branch: 'B1' });
        addEntry(b, 'branches');
        expect(newEntry(b, 'assertions')).toMatchObject({
            kind: 'equal_opl',
            branches: ['B1', 'B2'],
            unit: 'mm',
        });
    });

    it('routes new branches and folds through splitters with via selections', () => {
        const b = splitBench();
        addEntry(b, 'branches');
        addEntry(b, 'branches');
        const [reflected, transmitted] = b.branches!;
        expect(reflected).toMatchObject({
            to: { element: 'D1' },
            via: [{ element: 'BS', port: 'reflected' }],
        });
        expect(transmitted).toMatchObject({
            to: { element: 'D2' },
            via: [{ element: 'BS', port: 'transmitted' }],
        });
        expect(branchRoute(b, reflected!)).not.toBeNull();
        expect(branchRoute(b, transmitted!)).not.toBeNull();
        // Without the selection the route stops at the splitter.
        expect(branchRoute(b, { ...reflected!, via: undefined })).toBeNull();
        // A fold arrives on the input a branch declared for the same last output.
        reflected!.to.port = 'a';
        expect(newEntry(b, 'folds')).toMatchObject({ to: { element: 'D1', port: 'a' } });
    });

    it('offers no entry the engine would refuse', () => {
        const b = bench();
        b.connections = [];
        for (const collection of ['branches', 'folds', 'periscopes'] as const)
            expect(newEntry(b, collection)).toBeNull();
        expect(newEntry(b, 'assertions')).toBeNull();
        expect(newEntry(b, 'relays')).toBeNull();
        expect(addEntry(b, 'relays')).toBe(-1);
        expect(b.relays).toBeUndefined();

        const c = bench();
        addEntry(c, 'periscopes');
        expect(newEntry(c, 'periscopes')).toBeNull();
        c.elements[1]!.regions = [
            { port: 'r1', shape: { kind: 'circle', center: [0, 0], radius: 1 } },
        ];
        delete c.periscopes;
        expect(newEntry(c, 'periscopes')).toBeNull();

        for (let i = 0; i < 3; i++) addEntry(c, 'stages');
        expect(c.stages!.map((s) => s.members)).toEqual([['M1'], ['M2'], ['D']]);
        expect(newEntry(c, 'stages')).toBeNull();
    });

    it('keeps assertion units and targets within what the kind accepts', () => {
        const b = bench();
        addEntry(b, 'branches');
        addEntry(b, 'branches');
        const assertion: BenchAssertion = {
            id: 'A',
            kind: 'parity',
            branches: ['B1', 'B1'],
            target: 1,
            unit: 'count',
            tolerance: 0,
        };
        setAssertionKind(b, assertion, 'colinear');
        expect(assertion).toMatchObject({ branches: ['B1', 'B2'], unit: 'mrad' });
        assertion.unit = 'um';
        setAssertionKind(b, assertion, 'equal_opl');
        expect(assertion.unit).toBe('um');
        assertion.target = 5;
        setAssertionKind(b, assertion, 'parity');
        expect(assertion).toMatchObject({ unit: 'count', target: 0 });
        setAssertionKind(b, assertion, 'dispersion');
        expect(assertion).toMatchObject({
            band_nm: [600, 700],
            quantity: 'group_delay',
            unit: 'fs',
        });
        setAssertionQuantity(assertion, 'phase');
        expect(assertion.unit).toBe('rad');
        expect(assertionUnits(assertion)).toEqual(['rad']);
        setAssertionKind(b, assertion, 'image_rotation');
        expect(assertion.band_nm).toBeUndefined();
        expect(assertion.quantity).toBeUndefined();
        expect(assertionUnits(assertion)).toEqual(['mrad', 'rad']);
        expect(assertion.unit).toBe('rad');
        setAssertionKind(b, assertion, 'equal_opl');
        expect(assertion.unit).toBe('mm');
    });

    it('renames entries along with what refers to them', () => {
        const b = bench();
        addEntry(b, 'branches');
        addEntry(b, 'branches');
        addEntry(b, 'assertions');
        addEntry(b, 'relays');
        b.annotations = [{ target: { branch: 'B1' }, text: 'x' }];
        expect(renameEntry(b, 'branches', 0, 'B2')).toBe(false);
        expect(renameEntry(b, 'branches', 0, '')).toBe(false);
        expect(renameEntry(b, 'branches', 0, 'arm')).toBe(true);
        expect(b.assertions![0]!.branches).toEqual(['arm', 'B2']);
        expect(b.relays![0]!.branch).toBe('arm');
        expect(b.annotations[0]!.target).toEqual({ branch: 'arm' });

        addEntry(b, 'layers');
        b.elements[0]!.layer = 'H1';
        expect(renameEntry(b, 'layers', 0, 'deck')).toBe(true);
        expect(b.elements[0]!.layer).toBe('deck');
    });

    it('gives a new stage the first free element, posed where it stands', () => {
        const b = bench();
        addEntry(b, 'stages');
        expect(b.stages![0]!.members).toEqual(['M1']);
        addEntry(b, 'stages');
        expect(b.stages![1]!.members).toEqual(['M2']);
    });

    it('poses new stage members so the stage displacement leaves them in place', () => {
        const b = bench();
        const stage: BenchStage = {
            id: 'ST',
            members: [],
            reference_pose: {},
            axis: [0, 1, 0],
            travel: [-10, 10],
            position_mm: 2,
            pzt: { range_um: [0, 20], value_um: 10 },
        };
        setStageMembers(b, stage, ['M1', 'M1', 'nope']);
        expect(stage.members).toEqual(['M1']);
        expect(stage.reference_pose.M1!.rotation).toEqual([0, 0, 45]);
        expect(stage.reference_pose.M1!.position[1]).toBeCloseTo(97.99);
        // A member that stays keeps its pose even after the element moved.
        b.elements[0]!.position = [0, 0, 0];
        setStageMembers(b, stage, ['M1', 'D']);
        expect(stage.reference_pose.M1!.position[1]).toBeCloseTo(97.99);
        expect(stage.reference_pose.D!.position[0]).toBe(300);
        expect(stage.reference_pose.D!.position[1]).toBeCloseTo(97.99);
        setStageMembers(b, stage, ['D']);
        expect(Object.keys(stage.reference_pose)).toEqual(['D']);
    });

    it('converts zones between rectangles and polygons', () => {
        const zone: BenchZone = { id: 'Z', rect: { min: [1, 2], max: [5, 8] } };
        setZoneShape(zone, 'polygon');
        expect(zone.rect).toBeUndefined();
        expect(zone.polygon_mm).toEqual([
            [1, 2],
            [5, 2],
            [5, 8],
            [1, 8],
        ]);
        zone.polygon_mm!.push([3, 10]);
        setZoneShape(zone, 'rect');
        expect(zone.polygon_mm).toBeUndefined();
        expect(zone.rect).toEqual({ min: [1, 2], max: [5, 10] });
    });

    it('parses and formats point and id lists', () => {
        expect(parsePoints('0, 0; 10 0;10,5 ;')).toEqual([
            [0, 0],
            [10, 0],
            [10, 5],
        ]);
        expect(parsePoints('0, 0; 1')).toBeNull();
        expect(parsePoints('a, 1')).toBeNull();
        expect(
            formatPoints([
                [1, 2],
                [3.5, -4],
            ]),
        ).toBe('1, 2; 3.5, -4');
        expect(parseIds(' M1, M2 M1,,D ')).toEqual(['M1', 'M2', 'D']);
    });

    it('switches annotation targets', () => {
        const annotation = { target: { element: 'M1' }, text: 'x' };
        setAnnotationTarget(annotation, 'branch', 'B1');
        expect(annotation.target).toEqual({ branch: 'B1' });
        expect(annotationTarget(annotation)).toEqual(['branch', 'B1']);
    });

    it('turns substrates and phase plates on with valid defaults', () => {
        const splitter = element('BS', 'splitter');
        setSubstrate(splitter, true);
        expect(splitter.substrate).toMatchObject({ coated_face: 'front' });
        const lens = element('L', 'lens');
        setSubstrate(lens, true);
        expect(lens.substrate!.coated_face).toBeUndefined();
        setSubstrate(lens, false);
        expect(lens.substrate).toBeUndefined();

        setPhase(lens, true);
        setPhaseUnit(lens.phase!, 'radians');
        expect(lens.phase!.waves).toBeUndefined();
        expect(lens.phase!.radians).toBeCloseTo(Math.PI);
        setPhaseUnit(lens.phase!, 'waves');
        expect(lens.phase!.radians).toBeUndefined();
        expect(lens.phase!.waves).toBeCloseTo(0.5);
    });

    it('checks declared splitter phases for passivity as the engine does', () => {
        const half = { ...element('BS', 'splitter'), reflectance: 0.5, transmittance: 0.5 };
        expect(splitterPassive(half)).toBe(true);
        setSplitterPhase(half, true);
        expect(splitterPassive(half)).toBe(true);
        half.splitter_phase = { reflected_rad: 0, transmitted_rad: 0 };
        expect(splitterPassive(half)).toBe(false);
        // A lossy 40:40 split tolerates |cos Δφ| up to ¼; a Fresnel one is lossless.
        const lossy = { ...half, reflectance: 0.4, transmittance: 0.4 };
        lossy.splitter_phase = { reflected_rad: 1.4, transmitted_rad: 0 };
        expect(splitterPassive(lossy)).toBe(true);
        expect(splitterPassive({ ...lossy, index: 1.5 })).toBe(false);
        expect(splitterPassive({ ...lossy, kind: 'pbs' })).toBe(false);
        setSplitterPhase(lossy, false);
        expect(lossy.splitter_phase).toBeUndefined();
        // A phase plate on the splitter adds to φt, also on the symmetric default,
        // at every source wavelength.
        const plated = { ...half, splitter_phase: undefined };
        plated.phase = { radians: Math.PI / 2, at_wavelength_nm: 633 };
        expect(splitterPassive(plated)).toBe(false);
        plated.phase = { radians: Math.PI, at_wavelength_nm: 633 };
        expect(splitterPassive(plated, [633])).toBe(true);
        expect(splitterPassive(plated, [633, 1266])).toBe(false);
    });

    it('keeps a phase whose other unit would leave the engine range', () => {
        for (const sign of [1, -1]) {
            const big = { radians: sign * 800_000, at_wavelength_nm: 633 };
            expect(canSetPhaseUnit(big, 'waves')).toBe(false);
            expect(setPhaseUnit(big, 'waves')).toBe(false);
            expect(big).toEqual({ radians: sign * 800_000, at_wavelength_nm: 633 });
            const edge: BenchPhasePlate = {
                radians: sign * 1e5 * 2 * Math.PI,
                at_wavelength_nm: 633,
            };
            expect(setPhaseUnit(edge, 'waves')).toBe(true);
            expect(edge.waves).toBeCloseTo(sign * 1e5);
            // Every waves value the engine accepts fits in radians.
            const most = { waves: sign * PHASE_LIMITS.waves, at_wavelength_nm: 633 };
            expect(setPhaseUnit(most, 'radians')).toBe(true);
        }
    });

    it('moves the nominal output onto the first region and back off the last', () => {
        const b = bench();
        addEntry(b, 'branches');
        b.folds = [
            {
                id: 'F1',
                from: { element: 'M1', port: 'reflected' },
                to: { element: 'D', port: 'in' },
                via: [{ element: 'M1', port: 'reflected' }],
            },
        ];
        const mirror = b.elements[0]!;
        const first = addRegion(b, mirror)!;
        const second = addRegion(b, mirror)!;
        expect([first.port, second.port]).toEqual(['r1', 'r2']);
        expect(b.connections[1]).toEqual({ from: 'M1', port: 'r1', to: 'M2' });
        expect(b.folds[0]!.from.port).toBe('r1');
        expect(b.folds[0]!.via![0]!.port).toBe('r1');
        expect(branchRoute(b, b.branches![0]!)).not.toBeNull();

        expect(renameRegion(b, mirror, first, 'in')).toBe(false);
        expect(renameRegion(b, mirror, first, 'r2')).toBe(false);
        expect(first.port).toBe('r1');
        expect(renameRegion(b, mirror, first, 'upper')).toBe(true);
        expect(b.connections[1]!.port).toBe('upper');
        expect(b.folds[0]!.from.port).toBe('upper');
        expect(b.folds[0]!.via![0]!.port).toBe('upper');

        // A region something leaves through stays while it is not the last.
        b.connections.push({ from: 'M1', port: 'r2', to: 'D' });
        expect(regionUsers(b, mirror, 1)).toEqual(['→D']);
        expect(removeRegion(b, mirror, 1)).toBe(false);
        expect(regionUsers(b, mirror, 0)).toEqual(['→M2', 'F1']);
        expect(removeRegion(b, mirror, 0)).toBe(false);
        expect(mirror.regions).toHaveLength(2);
        b.connections.pop();
        expect(removeRegion(b, mirror, 1)).toBe(true);
        // Removing the last hands its connections back to the nominal output.
        expect(removeRegion(b, mirror, 0)).toBe(true);
        expect(mirror.regions).toBeUndefined();
        expect(b.connections[1]).toEqual({ from: 'M1', port: 'reflected', to: 'M2' });
        expect(b.folds[0]!.from.port).toBe('reflected');
    });

    it('refuses regions on periscope mirrors and coated parts', () => {
        const b = bench();
        addEntry(b, 'periscopes');
        const [m1, m2] = b.elements;
        expect(regionBlock(b, m1!)).toBe('regionInPeriscope');
        expect(addRegion(b, m1!)).toBeNull();
        expect(b.connections[1]!.port).toBe('reflected');
        delete b.periscopes;
        m2!.coating = { layers: [], substrate_index: 1.5 };
        expect(regionBlock(b, m2!)).toBe('regionCoated');
        expect(addRegion(b, m2!)).toBeNull();
        expect(m2!.regions).toBeUndefined();
        m1!.regions = Array.from({ length: MAX_REGIONS }, (_, i) => ({
            port: `p${i}`,
            shape: { kind: 'circle' as const, center: [0, 0] as [number, number], radius: 1 },
        }));
        expect(regionBlock(b, m1!)).toBe('regionLimit');
    });

    it('keeps referenced entries until their users are gone', () => {
        const b = bench();
        addEntry(b, 'branches');
        addEntry(b, 'branches');
        addEntry(b, 'assertions');
        addEntry(b, 'relays');
        b.annotations = [{ target: { branch: 'B1' }, text: 'note' }];
        expect(entryUsers(b, 'branches', 0)).toEqual(['A1', 'R1', '“note”']);
        expect(entryUsers(b, 'branches', 1)).toEqual(['A1']);
        expect(removeEntry(b, 'branches', 0)).toBe(false);
        expect(b.branches).toHaveLength(2);
        removeEntry(b, 'assertions', 0);
        removeEntry(b, 'relays', 0);
        removeEntry(b, 'annotations', 0);
        expect(removeEntry(b, 'branches', 0)).toBe(true);

        addEntry(b, 'layers');
        b.elements[2]!.layer = 'H1';
        expect(entryUsers(b, 'layers', 0)).toEqual(['D']);
        expect(removeEntry(b, 'layers', 0)).toBe(false);
        delete b.elements[2]!.layer;
        expect(removeEntry(b, 'layers', 0)).toBe(true);
        expect(b.layers).toBeUndefined();
    });

    it('keeps a single-branch assertion a parity check', () => {
        const b = bench();
        addEntry(b, 'branches');
        addEntry(b, 'assertions');
        const assertion = b.assertions![0]!;
        expect(canSetAssertionKind(b, assertion, 'dispersion')).toBe(false);
        expect(setAssertionKind(b, assertion, 'dispersion')).toBe(false);
        expect(assertion).toMatchObject({ kind: 'parity', branches: ['B1', 'B1'] });
        expect(assertionBranchChoices(b, assertion, 1)).toEqual(['B1']);
        addEntry(b, 'branches');
        expect(setAssertionKind(b, assertion, 'dispersion')).toBe(true);
        expect(assertion.branches).toEqual(['B1', 'B2']);
        // Two-branch kinds offer each slot every branch but the other slot's.
        expect(assertionBranchChoices(b, assertion, 0)).toEqual(['B1']);
        expect(assertionBranchChoices(b, assertion, 1)).toEqual(['B2']);
    });

    it('lets folds follow the input names branches declare', () => {
        const b = splitBench();
        addEntry(b, 'branches');
        b.branches![0]!.to.port = 'a';
        addEntry(b, 'folds');
        expect(b.folds![0]!.to).toEqual({ element: 'D1', port: 'a' });
        expect(removeEntry(b, 'branches', 0)).toBe(true);
        expect(b.folds![0]!.to.port).toBe('in');
        addEntry(b, 'branches');
        b.branches![0]!.to.port = 'b';
        syncFoldInputs(b);
        expect(b.folds![0]!.to.port).toBe('b');
    });

    it('lifts layer members with the layer height', () => {
        const b = bench();
        addEntry(b, 'layers');
        const layer = b.layers![0]!;
        expect(layer.height_mm).toBe(50);
        for (const e of b.elements) e.layer = 'H1';
        addEntry(b, 'stages');
        addEntry(b, 'periscopes');
        // M1 rides a stage and joins a periscope with M2; D stands alone.
        b.periscopes![0]!.upper = 'M2';
        setLayerHeight(b, layer, 60);
        expect(layer.height_mm).toBe(60);
        expect(b.elements.map((e) => e.position[2])).toEqual([50, 50, 60]);
        b.periscopes = undefined;
        setLayerHeight(b, layer, 75);
        expect(b.elements.map((e) => e.position[2])).toEqual([75, 75, 75]);
        expect(b.stages![0]!.reference_pose.M1!.position[2]).toBe(75);
    });

    it('seats a member of a vertical stage from the stage reading', () => {
        const b = bench();
        addEntry(b, 'layers');
        const layer = b.layers![0]!;
        b.elements[0]!.layer = 'H1';
        addEntry(b, 'stages');
        const stage = b.stages![0]!;
        stage.axis = [0, 0, 1];
        stage.reference_pose.M1!.position[2] = 50;
        // The stage moves before the element's position is refreshed.
        stage.position_mm = 10;
        setLayerHeight(b, layer, 60);
        const pose = stage.reference_pose.M1!.position;
        // The engine places it at reference + axis · displacement.
        expect(pose[2] + stage.axis[2] * stage.position_mm).toBe(60);
        expect(b.elements[0]!.position[2]).toBe(60);
    });

    it('returns mirrors leaving a periscope to their layer height', () => {
        const b = bench();
        addEntry(b, 'layers');
        b.elements[0]!.layer = 'H1';
        addEntry(b, 'periscopes');
        setLayerHeight(b, b.layers![0]!, 60);
        expect(b.elements[0]!.position[2]).toBe(50);
        expect(removeEntry(b, 'periscopes', 0)).toBe(true);
        expect(b.elements[0]!.position[2]).toBe(60);
        // Re-pairing likewise releases a mirror the periscope no longer holds.
        addEntry(b, 'periscopes');
        b.layers![0]!.height_mm = 70;
        setPeriscopePair(b, b.periscopes![0]!, ['M2', 'D']);
        expect(b.elements[0]!.position[2]).toBe(70);
    });

    it('keeps at least one member on a stage', () => {
        const b = bench();
        addEntry(b, 'stages');
        const stage = b.stages![0]!;
        expect(setStageMembers(b, stage, [])).toBe(false);
        expect(setStageMembers(b, stage, ['nope'])).toBe(false);
        expect(stage.members).toEqual(['M1']);
        expect(stage.reference_pose.M1).toBeDefined();
    });

    it('offers only valid mirror pairs to a periscope', () => {
        const b = bench();
        addEntry(b, 'periscopes');
        const periscope = b.periscopes![0]!;
        expect(periscopePairs(b)).toEqual([]);
        expect(periscopePairs(b, periscope)).toEqual([['M1', 'M2']]);
        // A mirror with regions leaves the list.
        b.elements[1]!.regions = [
            { port: 'r1', shape: { kind: 'circle', center: [0, 0], radius: 1 } },
        ];
        expect(periscopePairs(b, periscope)).toEqual([]);
    });

    it('stops adding at the engine limits', () => {
        const b = bench();
        for (let i = 0; i < COLLECTION_LIMITS.layers; i++) expect(addEntry(b, 'layers')).toBe(i);
        expect(newEntry(b, 'layers')).toBeNull();
        expect(addEntry(b, 'layers')).toBe(-1);
        expect(b.layers).toHaveLength(16);
        expect(MAX_RELAY_CHECKS).toBe(8);
    });

    it('switches region shapes keeping the centre', () => {
        const region = addRegion(bench(), element('A', 'aperture'))!;
        region.shape = { kind: 'circle', center: [1, 2], radius: 3 };
        setRegionShape(region, 'rect');
        expect(region.shape).toEqual({ kind: 'rect', center: [1, 2], size: [6, 6] });
        region.shape = { kind: 'rect', center: [1, 2], size: [4, 10] };
        setRegionShape(region, 'circle');
        expect(region.shape).toEqual({ kind: 'circle', center: [1, 2], radius: 2 });
    });
});
