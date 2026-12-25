// Story 1.5: WCAG 2.x contrast of every DESIGN.md Contrast-table pair, computed from the shipped theme.css values.
import { describe, expect, test } from 'vitest';
import { themeColours } from './design';

type Rgb = [number, number, number];

/** #RRGGBB or #RRGGBBAA as channels 0-255 and alpha 0-1. */
function parse(hex: string): { rgb: Rgb; alpha: number } {
	const value = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(hex);
	if (!value) throw new Error(`not a hex colour: ${hex}`);
	const channels = value[1].match(/../g)?.map((pair) => parseInt(pair, 16)) ?? [];
	return { rgb: channels as Rgb, alpha: value[2] ? parseInt(value[2], 16) / 255 : 1 };
}

/** `top` drawn over the opaque `under`. */
function over(top: string, under: Rgb): Rgb {
	const { rgb, alpha } = parse(top);
	return rgb.map((channel, index) => channel * alpha + under[index] * (1 - alpha)) as Rgb;
}

function luminance(rgb: Rgb): number {
	const [r, g, b] = rgb.map((channel) => {
		const c = channel / 255;
		return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
	});
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function ratio(foreground: Rgb, background: Rgb): number {
	const [light, dark] = [luminance(foreground), luminance(background)].sort((a, b) => b - a);
	return (light + 0.05) / (dark + 0.05);
}

// The DESIGN.md Contrast table, row by row: [foreground, backgrounds]. A translucent
// background sits on the surface after `@` (sel-chip is drawn on the forest selection).
const TEXT_PAIRS: [string, string[]][] = [
	['text', ['canvas', 'paper', 'chip', 'row-hover', 'clay-wash', 'lime-wash']],
	['text-2', ['canvas', 'paper', 'chip', 'row-hover', 'clay-wash', 'lime-wash']],
	['text-3', ['canvas', 'paper', 'chip', 'row-hover']],
	['clay', ['canvas', 'paper', 'row-hover', 'clay-wash']],
	['amber', ['canvas', 'paper', 'row-hover']],
	['slate', ['canvas', 'paper', 'row-hover']],
	['forest-ink', ['canvas', 'paper', 'forest-wash']],
	['on-forest', ['forest']],
	['sage', ['forest']],
	['sage-hi', ['forest', 'sel-chip@forest']],
	['ink', ['lime', 'lime-hover']],
	['side-text', ['ink', 'ink-2']],
	['side-muted', ['ink', 'ink-2']],
	['on-ink', ['ink']],
	['lime', ['ink-2']],
	['dq', ['canvas', 'paper', 'chip', 'row-hover', 'dq-wash']],
	['dq-muted', ['canvas', 'paper', 'chip', 'dq-wash']]
];

// Non-text (WCAG 1.4.11): field edges, the focus ring, the scroll thumb, the lime ring on forest and ink,
// the ink ring on the lime nav item and the forest-2 edge of the active segment and tab (Story 5.10).
const NON_TEXT_PAIRS: [string, string[]][] = [
	['field-border', ['canvas', 'paper', 'chip']],
	['scroll-thumb', ['paper']],
	['focus', ['canvas', 'paper', 'row-hover']],
	['lime', ['forest', 'ink', 'ink-2']],
	['ink', ['lime']],
	['forest-2', ['canvas']]
];

describe.each(['light', 'dark'] as const)('the %s theme', (theme) => {
	const colours = themeColours(theme);
	const opaque = (name: string): Rgb => {
		const [role, under] = name.split('@');
		const base: Rgb = under ? opaque(under) : [255, 255, 255];
		if (!colours[role]) throw new Error(`theme.css has no --${role}`);
		return over(colours[role], base);
	};
	const contrast = (foreground: string, background: string) => {
		const surface = opaque(background);
		return ratio(over(colours[foreground], surface), surface);
	};

	test.each(TEXT_PAIRS)('%s passes AA (4.5:1) on each of its surfaces', (foreground, surfaces) => {
		for (const surface of surfaces) {
			expect(contrast(foreground, surface), `${foreground} on ${surface}`).toBeGreaterThanOrEqual(
				4.5
			);
		}
	});

	test.each(NON_TEXT_PAIRS)('%s reaches 3:1 against its surfaces', (foreground, surfaces) => {
		for (const surface of surfaces) {
			expect(contrast(foreground, surface), `${foreground} on ${surface}`).toBeGreaterThanOrEqual(
				3
			);
		}
	});
});

test('the ratio follows WCAG: black on white is 21, a colour on itself is 1', () => {
	expect(ratio([0, 0, 0], [255, 255, 255])).toBeCloseTo(21, 5);
	expect(ratio([31, 59, 51], [31, 59, 51])).toBe(1);
	// DESIGN.md: the lowest text pair is dq-muted on dq-wash in Light, 4.86:1 (rounded to 4.9).
	const light = themeColours('light');
	const surface = over(light['dq-wash'], [255, 255, 255]);
	expect(ratio(over(light['dq-muted'], surface), surface)).toBeCloseTo(4.86, 2);
});
