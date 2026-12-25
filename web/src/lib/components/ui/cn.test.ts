// Item 123: `cn` merges the nine type sizes as sizes, so a text colour and a size keep each other.
import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { cn, TYPE_SIZES } from './cn';

test('cn knows each size of theme.css', () => {
	const theme = readFileSync(new URL('../../theme/theme.css', import.meta.url), 'utf8');
	const sizes = [...theme.matchAll(/^\s*--text-(\d{2}):/gm)].map((match) => match[1]);
	expect(sizes).toEqual(TYPE_SIZES);
});

test.each(TYPE_SIZES)('text-%s stays beside a colour and gives way to a later size', (size) => {
	expect(cn(`text-${size}`, 'text-text-2')).toBe(`text-${size} text-text-2`);
	expect(cn('text-text-3', `text-${size}`)).toBe(`text-text-3 text-${size}`);
	expect(cn(`text-${size}`, 'text-17 text-text-2')).toBe('text-17 text-text-2');
});
