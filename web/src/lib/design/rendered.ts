// Server-rendered HTML as tests read it: the interactive controls as tag and text, and the visible text.

/** Each interactive element as its tag and text, without generated ids. */
export function controls(html: string): string[] {
	const found = html.matchAll(/<(button|a|input|select|textarea)\b([^>]*)>(?:([\s\S]*?)<\/\1>)?/g);
	return [...found].map(([, tag, , inner = '']) => `${tag}:${text(inner)}`);
}

// NOTE: split on tags, not a regex replace: CodeQL flags that as incomplete HTML sanitisation.
export const text = (html: string): string =>
	html
		.split('<')
		.map((part, index) => {
			const end = part.indexOf('>');
			if (index === 0) return part;
			if (end < 0) return `<${part}`;
			return (part.startsWith('!--') ? '' : ' ') + part.slice(end + 1);
		})
		.join('')
		.replace(/\s+/g, ' ')
		.trim();
