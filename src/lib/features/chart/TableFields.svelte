<script lang="ts">
	import SigmaIcon from '@lucide/svelte/icons/sigma';
	import type { Aggregate, ChartSpec, Column, ShownColumn, Table } from '#lib/api/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as ToggleGroup from '#lib/components/ui/toggle-group/index.ts';
	import { Toggle } from '#lib/components/ui/toggle/index.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import ColumnTypeIcon from '#lib/features/catalog/ColumnTypeIcon.svelte';
	import { aggregates, aggregatesOf, shownColumn } from './spec.ts';

	interface Props {
		table: Table;
		spec: ChartSpec;
		onchange: (changes: Pick<ChartSpec, 'columns'> | Pick<ChartSpec, 'summaries'>) => void;
	}

	/** Chooses the columns of a table on a dashboard, and the rows at its end. */
	let { table, spec, onchange }: Props = $props();

	const id = $props.id();
	const shown = $derived(new Map(spec.columns.map((column) => [column.name, column])));
	const summaries = aggregatesOf('table');

	/** Columns keep the order that they have in the table. */
	function change(name: string, next: ShownColumn | null) {
		onchange({
			columns: table.columns.flatMap((column) => {
				const kept = column.name === name ? next : shown.get(column.name);
				return kept ? [kept] : [];
			})
		});
	}

	const show = (column: Column, isShown: boolean) =>
		change(column.name, isShown ? shownColumn(column) : null);

	const summarize = (chosen: string[]) =>
		onchange({ summaries: summaries.filter((name) => chosen.includes(name)) as Aggregate[] });
</script>

<!-- Not a fieldset: WebKit counts the height of its legend twice until the next click. -->
<Field.Field>
	<Field.Title>Columns</Field.Title>
	<div
		role="group"
		aria-label="Columns"
		class="flex max-h-44 flex-col gap-0.5 overflow-y-auto rounded-md border p-1.5"
	>
		{#each table.columns as column, index (column.name)}
			{const choice = $derived(shown.get(column.name))}
			<Field.Field orientation="horizontal" class="min-h-6 gap-2 pl-0.5">
				<Checkbox
					id="{id}-{index}"
					bind:checked={() => !!choice, (checked) => show(column, checked)}
				/>
				<Field.Label for="{id}-{index}" class="min-w-0 flex-1 font-normal">
					<ColumnTypeIcon type={column.type} />
					<span class="truncate" title={column.name}>{column.name}</span>
				</Field.Label>
				{#if choice && columnTypes[column.type].numeric}
					<Toggle
						size="sm"
						class="ml-auto"
						aria-label="Summarize {column.name}"
						title="Summarize at the end"
						bind:pressed={
							() => choice.summarized,
							(summarized) => change(column.name, { ...choice, summarized })
						}
					>
						<SigmaIcon />
					</Toggle>
				{/if}
			</Field.Field>
		{/each}
	</div>
	{#if spec.columns.length === 0}
		<Field.Error>Choose at least one column.</Field.Error>
	{/if}
</Field.Field>

<Field.Field>
	<Field.Title>Rows at the end</Field.Title>
	<ToggleGroup.Root
		type="multiple"
		variant="outline"
		size="sm"
		spacing={1}
		class="grid w-full grid-cols-3"
		aria-label="Rows at the end"
		bind:value={() => spec.summaries as string[], summarize}
	>
		{#each summaries as aggregate (aggregate)}
			<ToggleGroup.Item value={aggregate}>{aggregates[aggregate]}</ToggleGroup.Item>
		{/each}
	</ToggleGroup.Root>
	<Field.Description>
		They cover all rows that fit the filters, for the columns marked with Σ.
	</Field.Description>
</Field.Field>
