// Story 5.5: the URL of Reports → Audit trail holds the filters and the open entry, and its days are whole days of the reader.
import { afterEach, expect, test } from 'vitest';
import { KINDS, isDay, isFiltered, parseEntry, parseTrail, range, trailHref } from './filters';

const zone = process.env.TZ;
afterEach(() => {
	// An assignment of `undefined` would set the text "undefined".
	if (zone === undefined) delete process.env.TZ;
	else process.env.TZ = zone;
});

const parsed = (query: string) => parseTrail(new URLSearchParams(query));
const ID = '019b0000-0000-7000-8000-000000000012';

test('a link and the page read the same filters', () => {
	const filters = {
		type: 'scan.completed',
		kind: undefined,
		subject: 'grype_db:v6.1.10_2026-12-05T06:20:24Z&x=1',
		from: '2026-12-01',
		to: '2026-12-24'
	};
	const url = new URL(trailHref(filters, ID), 'http://localhost');
	expect(url.pathname).toBe('/reports/audit-trail');
	expect(parseTrail(url.searchParams)).toEqual(filters);
	expect(parseEntry(url.searchParams)).toBe(ID);
	expect(trailHref({})).toBe('/reports/audit-trail');
	expect(isFiltered(parsed(''))).toBe(false);
	expect(isFiltered(parsed('kind=software'))).toBe(true);
});

test('an unknown value is no filter, and one subject takes the place of its kind', () => {
	const none = {
		type: undefined,
		kind: undefined,
		subject: undefined,
		from: undefined,
		to: undefined
	};
	expect(parsed('type=&kind=robots&subject=%00&from=yesterday&to=2026-02-31')).toEqual(none);
	expect(parsed(`kind=other&subject=${'x'.repeat(1025)}&type=${'x'.repeat(201)}`)).toEqual(none);
	expect(parsed('kind=software&subject=key:1')).toEqual({ ...none, subject: 'key:1' });
	expect(KINDS).not.toContain('other');
	for (const bad of ['', '1', `${ID}x`, '../../sessions'])
		expect(parseEntry(new URLSearchParams({ entry: bad })), bad).toBeNull();
});

test('a last day before the first is no filter, so the list never asks for what the API refuses', () => {
	expect(parsed('from=2026-12-26&to=2026-12-24')).toMatchObject({
		from: '2026-12-26',
		to: undefined
	});
	expect(parsed('from=2026-12-24&to=2026-12-24').to).toBe('2026-12-24');
});

test('a day is a real day of the calendar', () => {
	for (const day of ['2024-02-29', '1970-01-01', '2999-12-31']) expect(isDay(day), day).toBe(true);
	for (const bad of ['2026-02-29', '2026-13-01', '2026-00-10', '0002-12-24', '2026-1-1', ''])
		expect(isDay(bad), bad).toBe(false);
});

test('From and To are whole days in the zone of the reader, also when the clock changes', () => {
	process.env.TZ = 'Europe/Berlin';
	// 28 March 2027 has 23 hours there.
	expect(range({ from: '2027-03-28', to: '2027-03-28' })).toEqual({
		from: '2027-03-27T23:00:00.000Z',
		to: '2027-03-28T22:00:00.000Z'
	});
	process.env.TZ = 'Pacific/Auckland';
	expect(range({ to: '2026-12-31' })).toEqual({
		from: undefined,
		to: '2026-12-31T11:00:00.000Z'
	});
	expect(range({})).toEqual({ from: undefined, to: undefined });
});
