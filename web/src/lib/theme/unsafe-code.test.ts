// Item 110: ESLint refuses text that runs or renders as code in a .svelte file, which CodeQL does not read.
import { ESLint } from 'eslint';
import { expect, test } from 'vitest';

const eslint = new ESLint({ cwd: new URL('../../../', import.meta.url).pathname });
/** The rules that `source` breaks, linted as a component that is in the project. */
async function broken(source: string): Promise<(string | null)[]> {
	const [result] = await eslint.lintText(source, {
		filePath: 'src/lib/design/ErrorBand.svelte'
	});
	return result.messages.map((message) => message.ruleId);
}
const script = (code: string) =>
	`<script lang="ts">\n\tlet { text }: { text: string } = $props();\n\t${code}\n</script>\n\n<p>{text}</p>\n`;
const element = (markup: string) =>
	`<script lang="ts">\n\tlet { text = $bindable() }: { text: string } = $props();\n</script>\n\n${markup}\n`;

test.each([
	['no-eval', script('eval(text);')],
	['no-new-func', script('new Function(text)();')],
	['no-implied-eval', script("setTimeout('alert(1)', 1);")],
	['no-script-url', script("window.location.href = 'javascript:alert(1)';")],
	['no-restricted-properties', script('document.body.innerHTML = text;')],
	['no-restricted-properties', script("document.body.insertAdjacentHTML('beforeend', text);")],
	['no-restricted-properties', script('document.write(text);')],
	['no-restricted-syntax', element('<a href="javascript:alert(1)">{text}</a>')],
	['no-restricted-syntax', element('<iframe title={text} srcdoc={text}></iframe>')],
	['no-restricted-syntax', element('<div contenteditable="true" bind:innerHTML={text}></div>')],
	['svelte/no-at-html-tags', element('{@html text}')]
])(
	'%s refuses a bad sample',
	async (rule, source) => {
		expect(await broken(source)).toContain(rule);
	},
	30_000
);

test('a component that renders text as text passes', async () => {
	expect(await broken(script("console.error('failed', text);"))).toEqual([]);
}, 30_000);
