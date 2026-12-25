<script lang="ts">
	import ChartColumnIcon from '@lucide/svelte/icons/chart-column';
	import ChartLineIcon from '@lucide/svelte/icons/chart-line';
	import ChartPieIcon from '@lucide/svelte/icons/chart-pie';
	import type { Aggregate, ChartKind, ChartSpec, Grain } from '#lib/api/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as ToggleGroup from '#lib/components/ui/toggle-group/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import ChoiceSelect from './ChoiceSelect.svelte';
	import {
		aggregates,
		grains,
		grainsOf,
		isAdditive,
		normalizeSpec,
		numericColumns,
		suggestSpec
	} from './spec.ts';

	interface Props {
		spec: ChartSpec;
		onchange: (spec: ChartSpec) => void;
	}

	/** Connects a chart with a table and its columns. */
	let { spec, onchange }: Props = $props();

	const kinds = [
		{ value: 'bar', label: 'Bars', icon: ChartColumnIcon },
		{ value: 'line', label: 'Lines', icon: ChartLineIcon },
		{ value: 'pie', label: 'Pie', icon: ChartPieIcon }
	] satisfies { value: ChartKind; label: string; icon: unknown }[];

	const catalog = useCatalog();
	const table = $derived(catalog.get(spec.table));
	const columns = $derived(table?.columns ?? []);
	const isPie = $derived(spec.kind === 'pie');
	const periods = $derived(grainsOf(columns.find((column) => column.name === spec.x)));

	const change = (changes: Partial<ChartSpec>) =>
		onchange(normalizeSpec({ ...spec, ...changes }, table));

	function connect(name: string) {
		const next = catalog.get(name);
		if (next && name !== spec.table) onchange(suggestSpec(next, spec.kind));
	}
</script>

<Field.Group>
	<Field.Field>
		<Field.Title>Chart</Field.Title>
		<ToggleGroup.Root
			type="single"
			variant="outline"
			class="w-full"
			aria-label="Kind of chart"
			bind:value={() => spec.kind, (kind) => kind && change({ kind: kind as ChartKind })}
		>
			{#each kinds as { value, label, icon: Icon } (value)}
				<ToggleGroup.Item {value} class="flex-1"><Icon /> {label}</ToggleGroup.Item>
			{/each}
		</ToggleGroup.Root>
	</Field.Field>

	<Field.Field>
		<Field.Title>Table</Field.Title>
		<ChoiceSelect
			label="Table"
			placeholder="Choose a table"
			options={catalog.tables.map(({ name }) => ({ value: name, label: name }))}
			value={spec.table}
			onchange={connect}
		/>
	</Field.Field>

	<Field.Field>
		<Field.Title>{isPie ? 'Slices' : 'X axis'}</Field.Title>
		<ColumnSelect
			{columns}
			label={isPie ? 'Slices' : 'X axis'}
			value={spec.x}
			onchange={(x) => change({ x })}
		/>
		{#if periods.length > 0}
			<ChoiceSelect
				label="Group dates by"
				options={[
					{ value: '', label: 'Group dates automatically' },
					...periods.map((grain) => ({ value: grain, label: `By ${grains[grain].toLowerCase()}` }))
				]}
				value={spec.grain ?? ''}
				onchange={(grain) => change({ grain: (grain || null) as Grain | null })}
			/>
		{/if}
	</Field.Field>

	<Field.Field>
		<Field.Title>{isPie ? 'Size' : 'Y axis'}</Field.Title>
		<ColumnSelect
			columns={table ? numericColumns(table) : []}
			label={isPie ? 'Size' : 'Y axis'}
			emptyLabel="Number of rows"
			value={spec.y ?? ''}
			onchange={(y) => change({ y: y || null })}
		/>
		{#if spec.y !== null && !isPie}
			<ChoiceSelect
				label="How to combine rows"
				options={Object.entries(aggregates).map(([value, label]) => ({ value, label }))}
				value={spec.aggregate}
				onchange={(aggregate) => change({ aggregate: aggregate as Aggregate })}
			/>
		{/if}
		<Field.Description>
			{#if spec.y === null}
				Counts the rows {isPie ? 'of each slice' : 'at each x value'}.
			{:else}
				Combines all rows {isPie ? 'of a slice' : 'with the same x value'}.
			{/if}
		</Field.Description>
	</Field.Field>

	{#if !isPie}
		<Field.Field>
			<Field.Title>Category</Field.Title>
			<ColumnSelect
				{columns}
				label="Category"
				emptyLabel="None"
				value={spec.category ?? ''}
				onchange={(category) => change({ category: category || null })}
			/>
			<Field.Description>
				{#if spec.kind === 'line'}
					Draws a line for each value.
				{:else if isAdditive(spec)}
					Stacks the bars by the values of this column.
				{:else}
					Puts a bar for each value side by side, because only totals can be stacked.
				{/if}
			</Field.Description>
		</Field.Field>
	{/if}
</Field.Group>
