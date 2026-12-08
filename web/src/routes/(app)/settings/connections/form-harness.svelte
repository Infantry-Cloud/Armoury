<!-- Test page: hands ConnectionForm the connection in `data`, so query-harness.svelte can render the form alone. -->
<script lang="ts">
	import ConnectionForm from './ConnectionForm.svelte';
	import type { Connection } from './connections';

	let { data }: { data: { connection?: Connection } } = $props();
</script>

<ConnectionForm connection={data.connection} onDone={() => {}} />
