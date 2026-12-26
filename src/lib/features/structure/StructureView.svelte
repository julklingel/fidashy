<script lang="ts">
	import Link2Icon from '@lucide/svelte/icons/link-2';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import TablePropertiesIcon from '@lucide/svelte/icons/table-properties';
	import { toast } from 'svelte-sonner';
	import { resolve } from '$app/paths';
	import { messageOf, type Structure } from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { count } from '#lib/format.ts';
	import AddTablesDialog from './AddTablesDialog.svelte';
	import StructureCanvas from './StructureCanvas.svelte';
	import { useStructures } from './structures.svelte.ts';

	let { structure }: { structure: Structure } = $props();

	const catalog = useCatalog();
	const structures = useStructures();

	let search = $state('');
	let adding = $state(false);

	const tables = $derived(
		structure.tables.flatMap(({ table: name, position }) => {
			const table = catalog.get(name);
			return table ? { ...table, position } : [];
		})
	);
	const missing = $derived(
		catalog.tables.filter(({ name }) => !structure.tables.some(({ table }) => table === name))
	);
	const term = $derived(search.trim().toLowerCase());
	const found = $derived.by(() => {
		if (!term) return tables;
		return tables.filter(
			(table) =>
				table.name.toLowerCase().includes(term) ||
				table.columns.some((column) => column.name.toLowerCase().includes(term))
		);
	});

	async function tidyUp() {
		try {
			await structures.resetPositions(structure.id);
		} catch (error) {
			toast.error(messageOf(error));
		}
	}
</script>

{#snippet addTables()}
	<Button disabled={missing.length === 0} onclick={() => (adding = true)}>
		<PlusIcon data-icon="inline-start" /> Add tables
	</Button>
{/snippet}

<PageHeader
	title={structure.name}
	detail={tables.length > 0 ? count(tables.length, 'table') : undefined}
>
	{#snippet actions()}
		{#if tables.length > 0}
			<Input
				type="search"
				class="w-56"
				placeholder="Find a table or column"
				aria-label="Find a table or column"
				bind:value={search}
			/>
			<Button variant="outline" disabled={!tables.some((table) => table.position)} onclick={tidyUp}>
				Tidy up
			</Button>
			<Button
				variant="outline"
				class="aria-disabled:pointer-events-none aria-disabled:opacity-50"
				href="{resolve('/link')}?structure={encodeURIComponent(structure.id)}"
				disabled={tables.every((table) => table.linked)}
			>
				<Link2Icon data-icon="inline-start" /> Link tables
			</Button>
			{@render addTables()}
		{/if}
	{/snippet}
</PageHeader>

{#if tables.length === 0}
	<Empty.Root class="h-full">
		<Empty.Header>
			<Empty.Media variant="icon"><TablePropertiesIcon /></Empty.Media>
			<Empty.Title>No tables in this structure yet</Empty.Title>
			<Empty.Description>
				{#if catalog.tables.length > 0}
					Add the tables that you want to arrange and link here.
				{:else}
					Import a CSV file first. You can add its table here afterwards.
				{/if}
			</Empty.Description>
		</Empty.Header>
		<Empty.Content>
			{#if catalog.tables.length > 0}
				{@render addTables()}
			{:else}
				<Button href={resolve('/import')}>Import CSV</Button>
			{/if}
		</Empty.Content>
	</Empty.Root>
{:else if found.length === 0}
	<p class="py-16 text-center text-muted-foreground">
		No table or column contains “{search.trim()}”.
	</p>
{:else}
	<StructureCanvas structureId={structure.id} {tables} {found} />
{/if}

{#if adding}
	<AddTablesDialog {structure} tables={missing} onclose={() => (adding = false)} />
{/if}
