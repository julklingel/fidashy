<script lang="ts">
	import BinaryIcon from '@lucide/svelte/icons/binary';
	import ChartAreaIcon from '@lucide/svelte/icons/chart-area';
	import ChartBarIcon from '@lucide/svelte/icons/chart-bar';
	import ChartColumnIcon from '@lucide/svelte/icons/chart-column';
	import ChartLineIcon from '@lucide/svelte/icons/chart-line';
	import ChartPieIcon from '@lucide/svelte/icons/chart-pie';
	import CircleGaugeIcon from '@lucide/svelte/icons/circle-gauge';
	import Link2Icon from '@lucide/svelte/icons/link-2';
	import Table2Icon from '@lucide/svelte/icons/table-2';
	import type { Aggregate, ChartKind, ChartSpec, Filter, Grain } from '#lib/api/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as ToggleGroup from '#lib/components/ui/toggle-group/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import FilterBar from '#lib/features/filter/FilterBar.svelte';
	import { checkNew } from '#lib/features/filter/filters.ts';
	import ChoiceSelect from './ChoiceSelect.svelte';
	import {
		aggregates,
		aggregatesOf,
		changeKind,
		grains,
		grainsOf,
		isAdditive,
		isRound,
		normalizeSpec,
		numericColumns,
		problems,
		suggestSpec
	} from './spec.ts';
	import TableFields from './TableFields.svelte';

	interface Props {
		spec: ChartSpec;
		onchange: (spec: ChartSpec) => void;
	}

	/** Connects a chart with a table and its columns. */
	let { spec, onchange }: Props = $props();

	const kinds = [
		{ value: 'bar', label: 'Vertical bars', icon: ChartColumnIcon },
		{ value: 'horizontalBar', label: 'Horizontal bars', icon: ChartBarIcon },
		{ value: 'line', label: 'Lines', icon: ChartLineIcon },
		{ value: 'area', label: 'Areas', icon: ChartAreaIcon },
		{ value: 'pie', label: 'Pie', icon: ChartPieIcon },
		{ value: 'radial', label: 'Radial', icon: CircleGaugeIcon },
		{ value: 'card', label: 'Card (KPI)', icon: BinaryIcon },
		{ value: 'table', label: 'Table', icon: Table2Icon }
	] satisfies { value: ChartKind; label: string; icon: unknown }[];

	const onAxes = { x: 'X axis', y: 'Y axis', each: 'with the same x value' };
	/** What the two columns are called, and which rows are combined. */
	const words: Record<Exclude<ChartKind, 'table'>, { x: string; y: string; each: string }> = {
		bar: onAxes,
		horizontalBar: { x: 'Bars', y: 'Length', each: 'of a bar' },
		line: onAxes,
		area: onAxes,
		pie: { x: 'Slices', y: 'Size', each: 'of a slice' },
		radial: { x: 'Rings', y: 'Length', each: 'of a ring' },
		card: { x: '', y: 'Number', each: 'that fit the filters' }
	};

	const catalog = useCatalog();
	const table = $derived(catalog.get(spec.table));
	const columns = $derived(table?.columns ?? []);
	const numbers = $derived(table ? numericColumns(table) : []);
	const combinations = $derived(aggregatesOf(spec.kind));
	const periods = $derived(grainsOf(columns.find((column) => column.name === spec.x)));

	const change = (changes: Partial<ChartSpec>) =>
		onchange(normalizeSpec({ ...spec, ...changes }, table));

	async function filter(filters: Filter[]): Promise<string | null> {
		const error = await checkNew(spec.table, spec.filters, filters);
		if (error === null) change({ filters });
		return error;
	}

	function connect(name: string) {
		const next = catalog.get(name);
		if (next && name !== spec.table) onchange(suggestSpec(next, spec.kind));
	}
</script>

<Field.Group>
	<Field.Field>
		<Field.Title>Show as</Field.Title>
		<ToggleGroup.Root
			type="single"
			variant="outline"
			spacing={1}
			class="grid w-full grid-cols-2"
			aria-label="Show as"
			bind:value={
				() => spec.kind, (kind) => kind && onchange(changeKind(spec, kind as ChartKind, table))
			}
		>
			{#each kinds as { value, label, icon: Icon } (value)}
				<ToggleGroup.Item {value} class="justify-start"><Icon /> {label}</ToggleGroup.Item>
			{/each}
		</ToggleGroup.Root>
	</Field.Field>

	<Field.Field>
		<Field.Title>Table</Field.Title>
		<ChoiceSelect
			label="Table"
			placeholder="Choose a table"
			options={catalog.tables.map(({ name, linked }) => ({
				value: name,
				label: name,
				icon: linked ? Link2Icon : Table2Icon
			}))}
			value={spec.table}
			onchange={connect}
		/>
	</Field.Field>

	{#if spec.kind === 'table'}
		{#if table}<TableFields {table} {spec} onchange={change} />{/if}
	{:else}
		{const { x, y, each } = $derived(words[spec.kind])}
		{#if spec.kind !== 'card'}
			<Field.Field>
				<Field.Title>{x}</Field.Title>
				<ColumnSelect {columns} label={x} value={spec.x} onchange={(x) => change({ x })} />
				{#if periods.length > 0}
					<ChoiceSelect
						label="Group dates by"
						options={[
							{ value: '', label: 'Group dates automatically' },
							...periods.map((grain) => ({
								value: grain,
								label: `By ${grains[grain].toLowerCase()}`
							}))
						]}
						value={spec.grain ?? ''}
						onchange={(grain) => change({ grain: (grain || null) as Grain | null })}
					/>
				{/if}
			</Field.Field>
		{/if}

		<Field.Field>
			<Field.Title>{y}</Field.Title>
			<ColumnSelect
				columns={numbers}
				label={y}
				emptyLabel="Number of rows"
				value={spec.y ?? ''}
				onchange={(y) => change({ y: y || null })}
			/>
			{#if spec.y !== null && combinations.length > 1}
				<ChoiceSelect
					label="How to combine rows"
					options={combinations.map((value) => ({ value, label: aggregates[value] }))}
					value={spec.aggregate}
					onchange={(aggregate) => change({ aggregate: aggregate as Aggregate })}
				/>
			{/if}
			<Field.Description>
				{#if table && numbers.length === 0}
					“{table.name}” has no columns with numbers. You can change the type of a column in the
					table.
				{:else}
					{spec.y === null ? 'Counts' : 'Combines'} all rows {each}.
				{/if}
			</Field.Description>
		</Field.Field>

		{#if spec.kind !== 'card' && !isRound(spec.kind)}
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
					{:else if spec.kind === 'area'}
						{isAdditive(spec)
							? 'Stacks an area for each value.'
							: 'Draws an area for each value, because only totals can be stacked.'}
					{:else if isAdditive(spec)}
						Stacks the bars by the values of this column.
					{:else}
						Puts a bar for each value side by side, because only totals can be stacked.
					{/if}
				</Field.Description>
			</Field.Field>
		{/if}
	{/if}

	{#if table}
		<Field.Field>
			<Field.Title>Filters</Field.Title>
			<FilterBar {table} filters={spec.filters} onchange={filter} />
			{#if problems(spec, table).has('filters')}
				<Field.Error>Remove the filters on columns that do not exist any more.</Field.Error>
			{:else}
				<Field.Description>Only rows that fit all filters are used.</Field.Description>
			{/if}
		</Field.Field>
	{/if}
</Field.Group>
