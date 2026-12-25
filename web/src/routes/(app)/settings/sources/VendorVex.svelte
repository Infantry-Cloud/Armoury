<!-- Sources → Vendor statements (VEX) (EXPERIENCE Settings, Story 5.7): an analyst or admin imports a vendor's document; every role reads the documents, newest first, and opens one to see what it states. -->
<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { permits } from '$lib/command/registry';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import InlineError from '$lib/design/InlineError.svelte';
	import Loaded from '$lib/design/Loaded.svelte';
	import Pager from '$lib/design/Pager.svelte';
	import { keepPage } from '$lib/design/pager';
	import type { User } from '$lib/auth/session';
	import { vendorVex as words } from '$lib/messages/sources';
	import VendorStatements from './VendorStatements.svelte';
	import { PAGE_SIZE, documentsKey, loadDocuments, vexImportMutation } from './vendor-vex';

	let { role }: { role: User['role'] | undefined } = $props();

	const queryClient = useQueryClient();
	let files = $state<FileList | undefined>();
	let form = $state<HTMLFormElement>();
	let cursor = $state<string | undefined>();
	/** The document whose statements show. */
	let open = $state<string | undefined>();

	const upload = createMutation(() => ({
		...vexImportMutation(queryClient, globalThis.fetch),
		onSuccess() {
			// The refused file stays for another try; the imported one would only be refused.
			form?.reset();
			// The new document is on the first page.
			cursor = undefined;
		}
	}));
	const documents = createQuery(() => ({
		queryKey: documentsKey(cursor),
		queryFn: () => loadDocuments(globalThis.fetch, cursor),
		placeholderData: keepPage(documentsKey().slice(0, -1))
	}));
</script>

<section aria-labelledby="vendor-vex-title" class="flex flex-col gap-4" data-vendor-vex>
	<h3 id="vendor-vex-title" class="text-20 font-semibold">{words.title}</h3>
	<p class="text-14 text-text-2">{words.summary}</p>
	{#if permits(role, 'analyst')}
		<form
			bind:this={form}
			class="flex flex-col gap-2"
			aria-busy={upload.isPending}
			onsubmit={(event) => {
				event.preventDefault();
				const file = files?.[0];
				if (file && !upload.isPending) upload.mutate(file);
			}}
		>
			<label for="vex-file" class="text-14 font-medium">{words.file}</label>
			<input
				id="vex-file"
				type="file"
				accept=".json,application/json"
				required
				aria-describedby="vex-hint"
				class="max-w-full text-14"
				bind:files
			/>
			<p id="vex-hint" class="text-13 text-text-3">{words.hint}</p>
			<button
				type="submit"
				class="w-fit rounded-sm border border-input px-3 py-1.5 text-14 font-medium"
				disabled={upload.isPending}
			>
				{upload.isPending ? words.importing : words.import}
			</button>
		</form>
		{#if upload.error}
			<InlineError message={upload.error.message} />
		{/if}
		{#if upload.data}
			{@const { document, matched } = upload.data}
			<p class="text-14 font-medium wrap-anywhere" role="status" data-vex-imported>
				{words.imported(document.vendor, document.statements, matched)}
			</p>
		{/if}
	{:else}
		<p class="text-14 text-text-2">{words.readOnly}</p>
	{/if}
	<Loaded query={documents}>
		{#snippet skeleton()}
			<div class="flex flex-col gap-3">
				<Skeleton class="h-5 w-64 max-w-full" />
				<Skeleton class="h-12 w-full" />
			</div>
		{/snippet}
		{#snippet children(list)}
			{#if list.items.length === 0}
				<p class="text-14 text-text-2">{words.none}</p>
			{:else}
				<ul
					class="flex flex-col divide-y divide-rule border-y border-rule"
					aria-label={words.documents}
				>
					{#each list.items as document (document.id)}
						{@const shown = open === document.id}
						{@const Chevron = shown ? ChevronDown : ChevronRight}
						<li>
							<button
								type="button"
								class="flex w-full items-start gap-3 px-2 py-row-y text-left -outline-offset-2 hover:bg-row-hover"
								aria-expanded={shown}
								aria-controls={shown ? `statements-${document.id}` : undefined}
								onclick={() => (open = shown ? undefined : document.id)}
								data-vex-document
							>
								<Chevron class="mt-0.5 size-4 shrink-0 text-text-3" aria-hidden="true" />
								<span class="flex min-w-0 flex-1 flex-col gap-1 text-14 wrap-anywhere text-text-2">
									<span class="text-15 font-semibold text-text">{document.vendor}</span>
									<span>
										{words.document(document.statements, document.format, document.issued_at)}
									</span>
									<span>{words.importedBy(document.imported_by, document.imported_at)}</span>
									{#if document.replaced_by}
										<span class="text-text-3">{words.replaced}</span>
									{/if}
								</span>
							</button>
							{#if shown}
								<div id="statements-{document.id}">
									<VendorStatements {document} />
								</div>
							{/if}
						</li>
					{/each}
				</ul>
				<Pager
					total={list.page.total}
					shown={list.items.length}
					pageSize={PAGE_SIZE}
					next={list.page.next_cursor}
					bind:cursor
				/>
			{/if}
		{/snippet}
	</Loaded>
</section>
