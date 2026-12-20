<!-- The feed status on Settings → Sources (UX-DR15): each feed's newest versions, last success and last failure with its reason; under OSV, what its mode adds (Story 4.13). -->
<script lang="ts">
	import { dayWords } from '$lib/messages/issues';
	import { FEED_NAMES, OSV_MODE_NOTES, sources as words } from '$lib/messages/sources';
	import { age } from '$lib/posture/posture';
	import type { FeedList } from './sources';

	let { list }: { list: FeedList } = $props();
</script>

<ul class="flex flex-col divide-y divide-rule border-y border-rule" data-feed-status>
	{#each list.feeds as feed (feed.feed)}
		{@const name = FEED_NAMES[feed.feed] ?? feed.feed}
		<li class="flex flex-col gap-1 py-3" data-feed={feed.feed}>
			<p class="text-15 font-semibold">{name}</p>
			{#if feed.feed === 'osv'}
				<p class="text-14 text-text-2" data-osv-mode={list.osv_mode}>
					{OSV_MODE_NOTES[list.osv_mode]}
				</p>
			{/if}
			<p class="text-14 text-text-2">
				{feed.last_success
					? words.lastSuccess(age(feed.last_success, list.as_of))
					: words.noSuccess}
			</p>
			<p class="text-14 break-words text-text-2" data-last-failure>
				{feed.last_failure
					? words.lastFailure(age(feed.last_failure.at, list.as_of), feed.last_failure.reason)
					: words.noFailure}
			</p>
			{#if feed.versions.length === 0}
				<p class="text-14 text-text-3">{words.noVersions}</p>
			{:else}
				<ul class="flex flex-col gap-0.5" aria-label={words.versionsLabel(name)}>
					{#each feed.versions as version, index (`${version.version}#${index}`)}
						<li class="font-mono text-12 break-all text-text-3">
							{words.versionLine(version.version, dayWords(version.as_of))}
						</li>
					{/each}
				</ul>
			{/if}
		</li>
	{/each}
</ul>
