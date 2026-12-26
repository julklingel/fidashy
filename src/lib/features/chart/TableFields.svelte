<script lang="ts">
	import GripVerticalIcon from '@lucide/svelte/icons/grip-vertical';
	import SigmaIcon from '@lucide/svelte/icons/sigma';
	import type { Aggregate, ChartSpec, Column, ShownColumn, Table } from '#lib/api/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as ToggleGroup from '#lib/components/ui/toggle-group/index.ts';
	import { Toggle } from '#lib/components/ui/toggle/index.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import ColumnTypeIcon from '#lib/features/catalog/ColumnTypeIcon.svelte';
	import { dragInside } from '#lib/drag.ts';
	import { cn } from '#lib/utils.ts';
	import { moveItem, slide } from './reorder.ts';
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

	/** The chosen columns in their order, then the others as they are in the table. */
	const listed = $derived([
		...spec.columns.flatMap(
			({ name }) => table.columns.find((column) => column.name === name) ?? []
		),
		...table.columns.filter(({ name }) => !shown.has(name))
	]);

	/** Height of a column in the list, with the gap below it. */
	const STEP = 26;
	let list = $state<HTMLElement>();
	/** The column that is dragged, where it would land, and how far the pointer is. */
	let drag = $state.raw<{ from: number; to: number; offset: number } | null>(null);

	function dragTo(from: number, distance: number) {
		const last = spec.columns.length - 1;
		const offset = Math.min(Math.max(distance, -from * STEP), (last - from) * STEP);
		drag = { from, to: from + Math.round(offset / STEP), offset };
	}

	const move = (from: number, to: number) =>
		onchange({ columns: moveItem(spec.columns, from, to) });

	function drop() {
		if (drag && drag.to !== drag.from) move(drag.from, drag.to);
		drag = null;
	}

	function moveByKey(event: KeyboardEvent, from: number) {
		const step = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0;
		if (step === 0) return;
		event.preventDefault();
		const to = from + step;
		if (to >= 0 && to < spec.columns.length) move(from, to);
	}

	const change = (name: string, next: ShownColumn) =>
		onchange({ columns: spec.columns.map((column) => (column.name === name ? next : column)) });

	const show = (column: Column, isShown: boolean) =>
		onchange({
			columns: isShown
				? [...spec.columns, shownColumn(column)]
				: spec.columns.filter(({ name }) => name !== column.name)
		});

	const summarize = (chosen: string[]) =>
		onchange({ summaries: summaries.filter((name) => chosen.includes(name)) as Aggregate[] });
</script>

<!-- Not a fieldset: WebKit counts the height of its legend twice until the next click. -->
<Field.Field>
	<Field.Title>Columns</Field.Title>
	<div
		role="group"
		aria-label="Columns"
		class="flex max-h-56 flex-col gap-0.5 overflow-y-auto rounded-md border p-1.5"
		bind:this={list}
	>
		{#each listed as column, index (column.name)}
			{const choice = $derived(shown.get(column.name))}
			{const isDragged = $derived(!!drag && drag.from === index)}
			<Field.Field
				orientation="horizontal"
				class={cn(
					'h-6 shrink-0 gap-2 rounded-sm',
					choice ? 'cursor-grab touch-none' : 'pl-5',
					isDragged && 'relative z-10 cursor-grabbing bg-accent shadow-sm',
					drag && !isDragged && 'transition-transform'
				)}
				style="transform: translateY({isDragged ? drag?.offset : slide(index, drag) * STEP}px)"
				{@attach choice &&
					dragInside(() => list, {
						onstart: () => dragTo(index, 0),
						onmove: (_, dy) => dragTo(index, dy),
						onend: drop,
						oncancel: () => (drag = null)
					})}
			>
				{#if choice}
					<!-- The arrow keys do what dragging does. -->
					<button
						type="button"
						class="pointer-events-none -mr-1.5 rounded-sm text-muted-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
						aria-label="Move {column.name} with the arrow keys"
						onkeydown={(event) => moveByKey(event, index)}
					>
						<GripVerticalIcon class="size-3.5" />
					</button>
				{/if}
				<Checkbox
					id="{id}-{index}"
					bind:checked={() => !!choice, (checked) => show(column, checked)}
				/>
				<Field.Label
					for="{id}-{index}"
					class={cn('min-w-0 flex-1 font-normal', choice && 'cursor-[inherit]')}
				>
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
	{:else}
		<Field.Description>Drag the columns to change their order.</Field.Description>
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
