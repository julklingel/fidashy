<script lang="ts">
	import EraserIcon from '@lucide/svelte/icons/eraser';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import SparklesIcon from '@lucide/svelte/icons/sparkles';
	import XIcon from '@lucide/svelte/icons/x';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { Table } from '#lib/api/index.ts';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import CheckOption from '#lib/components/CheckOption.svelte';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { count } from '#lib/format.ts';
	import { LinkEditor } from './link-editor.svelte.ts';
	import { unused } from './mapping.ts';

	let { table }: { table?: Table } = $props();

	const id = $props.id();
	const catalog = useCatalog();
	// The page creates a new editor for every table, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const editor = new LinkEditor(catalog, table);
	const available = $derived(catalog.tables.filter((table) => !table.linked));

	async function save() {
		if (!(await editor.save())) return;
		toast.success(editor.existing ? `Changed “${editor.name}”` : `Created “${editor.name}”`);
		await goto(resolve('/'));
	}
</script>

<PageHeader title={editor.existing ? `Edit links of “${editor.name}”` : 'New linked table'}>
	{#snippet actions()}
		<Button variant="ghost" href={resolve('/')}>Cancel</Button>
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
						{#if editor.suggesting}
							<Button variant="outline" size="sm" onclick={() => editor.clear()}>
								<EraserIcon data-icon="inline-start" /> Clear all
							</Button>
						{:else}
							<Button variant="outline" size="sm" onclick={() => editor.suggest()}>
								<SparklesIcon data-icon="inline-start" /> Suggest columns
							</Button>
						{/if}
					</div>
					<p class="text-xs text-muted-foreground">
						Choose which source columns belong together, such as cost and price, and name the
						result.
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
