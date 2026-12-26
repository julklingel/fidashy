<script lang="ts">
	import EraserIcon from '@lucide/svelte/icons/eraser';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import SparklesIcon from '@lucide/svelte/icons/sparkles';
	import SquareIcon from '@lucide/svelte/icons/square';
	import XIcon from '@lucide/svelte/icons/x';
	import { onDestroy } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { messageOf, type Structure, type Table } from '#lib/api/index.ts';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import CheckOption from '#lib/components/CheckOption.svelte';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { structureLink } from '#lib/features/structure/open.ts';
	import { useStructures } from '#lib/features/structure/structures.svelte.ts';
	import { count } from '#lib/format.ts';
	import { LinkEditor } from './link-editor.svelte.ts';
	import { unused } from './mapping.ts';

	interface Props {
		/** The linked table to change, or none for a new one. */
		table?: Table;
		/** Offers only the tables of this structure, and shows the result there. */
		structure?: Structure;
	}

	let { table, structure }: Props = $props();

	const id = $props.id();
	const ai = useAi();
	const catalog = useCatalog();
	const structures = useStructures();
	// The page creates a new editor for every table, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const editor = new LinkEditor(catalog, table);
	const available = $derived(
		catalog.tables.filter(
			({ name, linked }) =>
				!linked &&
				(!structure ||
					structure.tables.some(({ table }) => table === name) ||
					table?.linked?.sources.includes(name))
		)
	);
	const origin = $derived(structure ? structureLink(structure.id) : resolve('/'));

	const hasModel = $derived(ai.status?.isInstalled ?? false);
	let pairing = $state(false);
	onDestroy(() => pairing && void ai.stop());

	/** The same names need no AI, so this also works without the model. */
	async function suggest() {
		editor.suggest();
		if (!hasModel || editor.tables.length < 2) return;
		pairing = true;
		await editor.pair(ai);
		pairing = false;
	}

	async function save() {
		if (!(await editor.save())) return;
		toast.success(editor.existing ? `Changed “${editor.name}”` : `Created “${editor.name}”`);
		if (structure) {
			try {
				await structures.addTables(structure.id, [editor.name]);
			} catch (error) {
				toast.error(messageOf(error));
			}
		}
		await goto(origin);
	}
</script>

<PageHeader title={editor.existing ? `Edit links of “${editor.name}”` : 'New linked table'}>
	{#snippet actions()}
		<Button variant="ghost" href={origin}>Cancel</Button>
		<Button disabled={editor.problem !== null || editor.saving} onclick={save}>
			{#if editor.saving}<Spinner data-icon="inline-start" />{/if}
			{editor.existing ? 'Save' : 'Create'}
		</Button>
	{/snippet}
</PageHeader>

<div class="min-h-0 flex-1 overflow-auto p-4">
	<!-- Not a grid: WebKit would size its rows before the field group knows its width. -->
	<div class="flex flex-col gap-6">
		{#if editor.error}
			<Alert.Root variant="destructive">
				<Alert.Title>The linked table could not be saved</Alert.Title>
				<Alert.Description>{editor.error}</Alert.Description>
			</Alert.Root>
		{/if}

		<Field.Group class="max-w-2xl">
			{#if !editor.existing}
				<Field.Field>
					<Field.Label for="{id}-name">Name</Field.Label>
					<Input id="{id}-name" class="max-w-72" bind:value={editor.name} />
				</Field.Field>
			{/if}
			<Field.Set>
				<Field.Legend variant="label">Source tables</Field.Legend>
				<Field.Description>
					The linked table shows the rows of all of them, one table below the other. It changes
					whenever they do.
					{#if structure}You can choose from the tables in “{structure.name}”.{/if}
				</Field.Description>
				<div class="flex flex-wrap gap-x-6 gap-y-2">
					{#each available as source (source.name)}
						<CheckOption
							bind:checked={
								() => editor.sources.includes(source.name), () => editor.toggleSource(source)
							}
						>
							{source.name}
						</CheckOption>
					{/each}
				</div>
			</Field.Set>
		</Field.Group>

		{#if editor.tables.length > 0}
			<section class="grid justify-items-start gap-3" aria-labelledby="{id}-columns">
				<div class="grid gap-1">
					<div class="flex items-center gap-3">
						<h2 id="{id}-columns" class="font-medium">Columns</h2>
						<Button
							variant="outline"
							size="sm"
							disabled={pairing || (hasModel && ai.busy)}
							onclick={suggest}
						>
							{#if pairing}
								<Spinner data-icon="inline-start" />
							{:else}
								<SparklesIcon data-icon="inline-start" />
							{/if}
							Suggest columns
						</Button>
						{#if pairing}
							<Button variant="ghost" size="sm" disabled={ai.stopping} onclick={() => ai.stop()}>
								<SquareIcon data-icon="inline-start" /> Stop
							</Button>
						{:else}
							<Button variant="outline" size="sm" onclick={() => editor.clear()}>
								<EraserIcon data-icon="inline-start" /> Clear all
							</Button>
						{/if}
					</div>
					<p class="text-xs text-muted-foreground" role="status">
						{#if pairing}
							The AI looks for columns that belong together…
						{:else if editor.paired?.length}
							The AI put together {editor.paired
								.map(({ name, other }) => `“${name}” and “${other}”`)
								.join(', ')}. Check this before you save.
						{:else if editor.paired}
							The AI found no more columns that belong together.
						{:else}
							Choose which source columns belong together, such as cost and price, and name the
							result.
						{/if}
						{#if !hasModel && editor.tables.length > 1}
							The AI model can find columns with different names.
							<Button
								variant="link"
								size="xs"
								class="h-auto p-0"
								onclick={() => (ai.configuring = true)}
							>
								Set up AI
							</Button>
						{/if}
					</p>
				</div>
				<table class="text-left">
					<thead class="align-bottom">
						<tr>
							<th class="min-w-52 pr-3 pb-2 font-medium" scope="col">Linked column</th>
							{#each editor.tables as source (source.name)}
								{const left = $derived(unused(editor.mappings, source))}
								<th class="max-w-52 min-w-52 pr-3 pb-2" scope="col">
									<span class="block truncate font-medium" title={source.name}>{source.name}</span>
									<span
										class="block truncate text-xs font-normal text-muted-foreground"
										title={left.join(', ')}
									>
										{left.length > 0
											? `${count(left.length, 'column')} not used`
											: 'All columns used'}
									</span>
								</th>
							{/each}
							<th class="min-w-28 pr-3 pb-2 font-medium" scope="col">Type</th>
							<th><span class="sr-only">Remove</span></th>
						</tr>
					</thead>
					<tbody>
						{#each editor.mappings as mapping (mapping.id)}
							{const result = $derived(editor.typeOf(mapping))}
							<tr>
								<td class="pr-3 pb-2">
									<Input
										aria-label="Name of the linked column"
										placeholder="Name"
										bind:value={() => mapping.name, (name) => editor.rename(mapping, name)}
									/>
								</td>
								{#each editor.tables as source (source.name)}
									<td class="max-w-52 pr-3 pb-2">
										<ColumnSelect
											columns={source.columns}
											value={mapping.sources[source.name] ?? ''}
											label="Column of {source.name} for {mapping.name || 'the new column'}"
											emptyLabel="Leave empty"
											onchange={(column) => editor.assign(mapping, source.name, column)}
										/>
									</td>
								{/each}
								<td class="pr-3 pb-2 text-xs text-muted-foreground">
									{#if result?.mixed}
										<span class="text-warning" title="The source columns have different types">
											Text (mixed types)
										</span>
									{:else if result}
										{columnTypes[result.type].label}
									{/if}
								</td>
								<td class="pb-2">
									<Button
										variant="ghost"
										size="icon-sm"
										aria-label="Remove {mapping.name || 'the new column'}"
										onclick={() => editor.remove(mapping)}
									>
										<XIcon />
									</Button>
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
				<Button variant="outline" size="sm" onclick={() => editor.add()}>
					<PlusIcon data-icon="inline-start" /> Add column
				</Button>
			</section>
			{#if editor.problem}
				<p class="text-xs text-muted-foreground" role="status">{editor.problem}</p>
			{/if}
		{/if}
	</div>
</div>
