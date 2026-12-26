<script lang="ts">
	import BinaryIcon from '@lucide/svelte/icons/binary';
	import ChartAreaIcon from '@lucide/svelte/icons/chart-area';
	import ChartBarIcon from '@lucide/svelte/icons/chart-bar';
	import ChartColumnIcon from '@lucide/svelte/icons/chart-column';
	import ChartLineIcon from '@lucide/svelte/icons/chart-line';
	import ChartPieIcon from '@lucide/svelte/icons/chart-pie';
	import CircleGaugeIcon from '@lucide/svelte/icons/circle-gauge';
	import Grid3x3Icon from '@lucide/svelte/icons/grid-3x3';
	import MessageCircleQuestionMarkIcon from '@lucide/svelte/icons/message-circle-question-mark';
	import Link2Icon from '@lucide/svelte/icons/link-2';
	import Table2Icon from '@lucide/svelte/icons/table-2';
	import type { Aggregate, ChartKind, ChartSpec, Filter, Grain } from '#lib/api/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as ToggleGroup from '#lib/components/ui/toggle-group/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import FilterBar from '#lib/features/filter/FilterBar.svelte';
	import { checkNew } from '#lib/features/filter/filters.ts';
	import { timeColumns } from '#lib/features/filter/periods.ts';
	import PeriodSelect from '#lib/features/filter/PeriodSelect.svelte';
	import ChoiceSelect from './ChoiceSelect.svelte';
	import {
		acrossOptions,
		aggregates,
		aggregatesOf,
		changeKind,
		describeValue,
		finerGrains,
		grains,
		grainsOf,
		isAdditive,
		isRound,
		normalizeSpec,
		numericColumns,
		periodFilter,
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
		{ value: 'table', label: 'Table', icon: Table2Icon },
		{ value: 'matrix', label: 'Matrix', icon: Grid3x3Icon },
		{ value: 'chat', label: 'AI chat', icon: MessageCircleQuestionMarkIcon }
	] satisfies { value: ChartKind; label: string; icon: unknown }[];

	const onAxes = { x: 'X axis', y: 'Y axis', each: 'with the same x value' };
	/** What the two columns are called, and which rows are combined. */
	const words: Record<
		Exclude<ChartKind, 'table' | 'chat'>,
		{ x: string; y: string; each: string }
	> = {
		bar: onAxes,
		horizontalBar: { x: 'Bars', y: 'Length', each: 'of a bar' },
		line: onAxes,
		area: onAxes,
		pie: { x: 'Slices', y: 'Size', each: 'of a slice' },
		radial: { x: 'Rings', y: 'Length', each: 'of a ring' },
		card: { x: '', y: 'Number', each: 'that fit the filters' },
		matrix: { x: 'Rows', y: 'Values', each: 'of a cell' }
	};

	const catalog = useCatalog();
	const table = $derived(catalog.get(spec.table));
	const columns = $derived(table?.columns ?? []);
	const numbers = $derived(table ? numericColumns(table) : []);
	const combinations = $derived(aggregatesOf(spec.kind));
	const columnOf = (name: string | null) => columns.find((column) => column.name === name);
	const grainsFor = (name: string | null) => grainsOf(columnOf(name));
	/** Whether the rows of a matrix are longer periods that open into shorter ones. */
	const splitsDates = $derived(spec.detail !== null && spec.detail === spec.x);
	const periods = $derived(grainsFor(spec.x));
	const dates = $derived(table ? timeColumns(table) : []);
	const period = $derived(periodFilter(spec));
	const otherFilters = $derived(spec.filters.filter((filter) => filter !== period));
	const id = $props.id();

	const change = (changes: Partial<ChartSpec>) =>
		onchange(normalizeSpec({ ...spec, ...changes }, table));

	async function filter(filters: Filter[]): Promise<string | null> {
		const error = await checkNew(spec.table, spec.filters, filters);
		if (error === null) change({ filters: period ? [period, ...filters] : filters });
		return error;
	}

	/** Limits the chart to a period of one column, or no longer. */
	function limit(column: string, value: string | null) {
		const added: Filter[] = value ? [{ column, operator: 'during', values: [value] }] : [];
		change({ filters: [...added, ...otherFilters] });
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
		{#if spec.kind === 'chat'}
			<Field.Description>
				Answers questions about all rows of the table, and can change the dates and filters of the
				dashboard. The AI runs on this computer.
			</Field.Description>
		{/if}
	</Field.Field>

	{#if spec.kind === 'table'}
		{#if table}<TableFields {table} {spec} onchange={change} />{/if}
	{:else if spec.kind !== 'chat'}
		{const { x, y, each } = $derived(words[spec.kind])}
		{#if spec.kind !== 'card'}
			<Field.Field>
				<Field.Title>{x}</Field.Title>
				<ColumnSelect {columns} label={x} value={spec.x} onchange={(x) => change({ x })} />
				{#if splitsDates}
					{@render length(
						'Length of a period in the rows',
						periods.filter((grain) => finerGrains(columnOf(spec.x), grain).length > 0),
						spec.grain,
						(grain) => change({ grain })
					)}
				{:else}
					{@render grouping(periods, spec.grain, (grain) => change({ grain }))}
				{/if}
			</Field.Field>
			{#if spec.kind === 'matrix'}
				<Field.Field>
					<Field.Title>Rows inside</Field.Title>
					<ColumnSelect
						columns={columns.filter((column) => column.name !== spec.x || periods.length > 0)}
						label="Rows inside"
						emptyLabel="None"
						value={spec.detail ?? ''}
						onchange={(detail) => change({ detail: detail || null })}
					/>
					{#if splitsDates}
						{@render length(
							'Length of a period inside',
							finerGrains(columnOf(spec.x), spec.grain),
							spec.detailGrain,
							(detailGrain) => change({ detailGrain })
						)}
					{:else}
						{@render grouping(grainsFor(spec.detail), spec.detailGrain, (detailGrain) =>
							change({ detailGrain })
						)}
					{/if}
					<Field.Description>
						{#if spec.detail === null}
							Lets each row open, like a category with its subcategories. Choose the same date again
							for years with their months.
						{:else}
							A click on a row opens and closes it. The row itself has the values of all rows
							inside.
						{/if}
					</Field.Description>
				</Field.Field>
			{/if}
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

		{#if spec.kind === 'card'}
			<Field.Field>
				<Field.Title>Per</Field.Title>
				<ColumnSelect
					{columns}
					label="Per"
					emptyLabel="All rows at once"
					value={spec.x}
					onchange={(x) => change({ x })}
				/>
				{#if periods.length > 0}
					{@render length('Length of a period', periods, spec.grain, (grain) => change({ grain }))}
				{/if}
				{#if spec.across}
					{const place = $derived(spec.grain ?? `“${spec.x}”`)}
					<ChoiceSelect
						label="How to combine them"
						options={acrossOptions.map((value) => ({
							value,
							label: `Then the ${aggregates[value].toLowerCase()} of them`
						}))}
						value={spec.across}
						onchange={(across) => change({ across: across as Aggregate })}
					/>
					<Field.Description>
						First works out “{describeValue(spec)}” for each {place}, then shows the {aggregates[
							spec.across as keyof typeof aggregates
						].toLowerCase()} of these values.
						{#if spec.grain && isAdditive(spec)}
							A {spec.grain} in between without rows counts as zero.
						{/if}
					</Field.Description>
				{:else}
					<Field.Description>
						Choose a date for numbers like the average per month, or a name for the average per
						shop.
					</Field.Description>
				{/if}
			</Field.Field>
		{:else if spec.kind === 'matrix'}
			<Field.Field>
				<Field.Title>Columns</Field.Title>
				<ColumnSelect
					{columns}
					label="Columns"
					emptyLabel="None"
					value={spec.category ?? ''}
					onchange={(category) => change({ category: category || null })}
				/>
				{@render grouping(grainsFor(spec.category), spec.categoryGrain, (categoryGrain) =>
					change({ categoryGrain })
				)}
				<Field.Description>Makes a column for each value.</Field.Description>
			</Field.Field>
			<Field.Field orientation="horizontal">
				<Checkbox
					id="{id}-totals"
					bind:checked={() => spec.totals, (totals) => change({ totals })}
				/>
				<Field.Label for="{id}-totals" class="font-normal">Show totals</Field.Label>
			</Field.Field>
		{:else if !isRound(spec.kind)}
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

	{#if dates.length > 0 && spec.kind !== 'chat'}
		<Field.Field>
			<Field.Title>Dates</Field.Title>
			<PeriodSelect
				class="w-full justify-start"
				value={period?.values[0] ?? null}
				onchange={(value) => limit(period?.column ?? dates[0]?.name ?? '', value)}
			/>
			{#if period && dates.length > 1}
				<ColumnSelect
					columns={dates}
					label="Dates to limit"
					value={period.column}
					onchange={(column) => limit(column, period.values[0] ?? null)}
				/>
			{/if}
			<Field.Description>
				{period
					? 'Stays like this when the dashboard shows other dates.'
					: 'Follows the dates of the dashboard.'}
			</Field.Description>
		</Field.Field>
	{/if}

	{#if table && spec.kind !== 'chat'}
		<Field.Field>
			<Field.Title>Filters</Field.Title>
			<FilterBar {table} filters={otherFilters} onchange={filter} />
			{#if problems(spec, table).has('filters')}
				<Field.Error>Remove the filters on columns that do not exist any more.</Field.Error>
			{:else}
				<Field.Description>Only rows that fit all filters are used.</Field.Description>
			{/if}
		</Field.Field>
	{/if}
</Field.Group>

<!-- How the dates of a column are grouped, if it has any. -->
{#snippet grouping(periods: Grain[], value: Grain | null, onchange: (grain: Grain | null) => void)}
	{#if periods.length > 0}
		<ChoiceSelect
			label="Group dates by"
			options={[
				{ value: '', label: 'Group dates automatically' },
				...periods.map((grain) => ({ value: grain, label: `By ${grains[grain].toLowerCase()}` }))
			]}
			value={value ?? ''}
			onchange={(grain) => onchange((grain || null) as Grain | null)}
		/>
	{/if}
{/snippet}

{#snippet length(
	label: string,
	periods: Grain[],
	value: Grain | null,
	onchange: (grain: Grain) => void
)}
	<ChoiceSelect
		{label}
		options={periods.map((grain) => ({ value: grain, label: grains[grain] }))}
		value={value ?? ''}
		onchange={(grain) => onchange(grain as Grain)}
	/>
{/snippet}
