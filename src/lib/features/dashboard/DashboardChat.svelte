<script lang="ts">
	import type { Chart } from '#lib/api/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import ChatView from '#lib/features/chat/ChatView.svelte';
	import { useConversations, type ChatHost } from '#lib/features/chat/conversation.svelte.ts';
	import { mergeFilters } from '#lib/features/chat/describe.ts';
	import type { Board } from './board.svelte.ts';

	/** A chat that can change the dates and filters of its dashboard. */
	let { chart, board }: { chart: Chart; board: Board } = $props();

	const catalog = useCatalog();
	const conversations = useConversations();
	const table = $derived(catalog.get(chart.spec.table));

	async function setFilters(table: string, filters: ReturnType<Board['filtersOf']>) {
		const error = await board.setFilters(table, filters);
		if (error !== null) throw new Error(error);
	}

	const host: ChatHost = {
		async setPeriod(period) {
			const before = board.slice.period;
			await board.setSlice({ period });
			return () => board.setSlice({ period: before });
		},
		async setFilters(filters) {
			const name = chart.spec.table;
			const before = board.filtersOf(name);
			await setFilters(name, mergeFilters(before, filters));
			return () => setFilters(name, before);
		}
	};
</script>

{#if table}
	{#key table.name}
		<ChatView
			{table}
			{host}
			conversation={conversations.get(chart.id, table.name)}
			dateColumn={board.dateColumn(table) || null}
			limited={board.limitsOf(chart.spec, table).length > 0}
		/>
	{/key}
{:else}
	<p class="grid size-full place-items-center text-center text-muted-foreground" role="alert">
		The table “{chart.spec.table}” does not exist any more.
	</p>
{/if}
