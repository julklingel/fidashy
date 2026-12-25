<script lang="ts">
	import Link2Icon from '@lucide/svelte/icons/link-2';
	import Table2Icon from '@lucide/svelte/icons/table-2';
	import type { Table } from '#lib/api/index.ts';

	/** Tells linked tables from others. */
	let { table, class: className }: { table: Table; class?: string } = $props();
</script>

{#if table.linked}<Link2Icon class={className} />{:else}<Table2Icon class={className} />{/if}
