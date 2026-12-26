<script lang="ts">
	import Undo2Icon from '@lucide/svelte/icons/undo-2';
	import { toast } from 'svelte-sonner';
	import { messageOf, type ChatSource, type Table } from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DataTable from '#lib/components/ui/table/index.ts';
	import { openRowsWindow } from '#lib/features/browse/rows-window.ts';
	import { formatValue } from '#lib/features/chart/labels.ts';
	import { describePeriod } from '#lib/features/filter/periods.ts';
	import { count } from '#lib/format.ts';
	import CategorizeRequest from './CategorizeRequest.svelte';
	import type { Turn } from './conversation.svelte.ts';
	import {
		describeChange,
		describeOrder,
		describeRows,
		describeValues,
		groupLabel,
		withName
	} from './describe.ts';

	interface Props {
		turn: Turn;
		table: Table;
		onask: (question: string) => void;
	}

	/** What came of a question. */
	let { turn, table, onask }: Props = $props();

	const outcome = $derived(turn.reply?.outcome);

	const numeric = $derived(
		new Set(
			table.columns
				.filter(({ type }) => type === 'integer' || type === 'decimal')
				.map(({ name }) => name)
		)
	);

	function showRows({ filters }: ChatSource) {
		openRowsWindow({ name: turn.text, table: table.name, filters }).catch((error) =>
			toast.error(messageOf(error))
		);
	}
</script>

{#snippet about(what: string)}
	<p class="text-muted-foreground">{what}</p>
{/snippet}

{#snippet more(source: ChatSource)}
	<Button variant="outline" size="xs" class="w-fit" onclick={() => showRows(source)}>
		Show all these rows
	</Button>
{/snippet}

{#if turn.error}
	<p class="text-destructive" role="alert">{turn.error}</p>
{/if}
{#if outcome?.type === 'values'}
	{const [single] = $derived(outcome.groups)}
	{#if outcome.per === null || (outcome.groups.length === 1 && outcome.hidden === 0)}
		{#if outcome.per !== null && single}<p>{groupLabel(outcome, single.label)}</p>{/if}
		<p class="text-2xl leading-tight font-semibold tracking-tight tabular-nums">
			{single?.value == null ? 'No rows' : formatValue(single.value)}
		</p>
		{@render about(describeValues(outcome, table.columns))}
	{:else if outcome.groups.length === 0}
		<p>No row fits.</p>
		{@render about(describeValues(outcome, table.columns))}
	{:else}
		{@render about(describeValues(outcome, table.columns))}
		{const largest = $derived(
			Math.max(...outcome.groups.map(({ value }) => Math.abs(value ?? 0)), 0)
		)}
		<DataTable.Root>
			<DataTable.Body>
				{#each outcome.groups as { label, value }, index (index)}
					<DataTable.Row>
						<DataTable.Cell class="max-w-40 truncate" title={groupLabel(outcome, label)}>
							{groupLabel(outcome, label)}
						</DataTable.Cell>
						<DataTable.Cell class="w-1/3" aria-hidden="true">
							<div
								class="h-1.5 rounded-full bg-primary"
								style:width="{largest > 0 ? (Math.abs(value ?? 0) / largest) * 100 : 0}%"
							></div>
						</DataTable.Cell>
						<DataTable.Cell class="text-right tabular-nums">
							{value === null ? '–' : formatValue(value)}
						</DataTable.Cell>
					</DataTable.Row>
				{/each}
			</DataTable.Body>
		</DataTable.Root>
		{#if outcome.hidden > 0}
			<p class="text-muted-foreground">
				{#if outcome.grain}
					Leaves out {count(outcome.hidden, `earlier ${outcome.grain}`)}.
				{:else}
					Leaves out {count(outcome.hidden, 'more value')} of {outcome.per}, which are
					{outcome.lowestFirst ? 'higher' : 'lower'}.
				{/if}
			</p>
		{/if}
	{/if}
	{@render more(outcome.source)}
{:else if outcome?.type === 'rows'}
	{#if outcome.rows.length === 0}
		<p>No row fits.</p>
		{@render about(
			`${describeOrder(outcome)} · ${describeRows(outcome.source.filters, table.columns)}`
		)}
	{:else}
		{const [first = null] = $derived(outcome.rows[0] ?? [])}
		{#if numeric.has(outcome.column) && first !== null}
			<p class="text-2xl leading-tight font-semibold tracking-tight tabular-nums">
				{formatValue(Number(first))}
			</p>
		{/if}
		{@render about(
			`${describeOrder(outcome)} · ${describeRows(outcome.source.filters, table.columns)}`
		)}
		<DataTable.Root>
			<DataTable.Header>
				<DataTable.Row>
					{#each outcome.columns as name (name)}
						<DataTable.Head class={numeric.has(name) ? 'text-right' : undefined}>
							{name}
						</DataTable.Head>
					{/each}
				</DataTable.Row>
			</DataTable.Header>
			<DataTable.Body>
				{#each outcome.rows as row, index (index)}
					<DataTable.Row>
						{#each outcome.columns as name, column (name)}
							{const value = $derived(row[column] ?? null)}
							<DataTable.Cell
								class={numeric.has(name) ? 'text-right tabular-nums' : 'max-w-48 truncate'}
								title={value ?? undefined}
							>
								{value !== null && numeric.has(name) ? formatValue(Number(value)) : value}
							</DataTable.Cell>
						{/each}
					</DataTable.Row>
				{/each}
			</DataTable.Body>
		</DataTable.Root>
	{/if}
	{@render more(outcome.source)}
{:else if outcome?.type === 'setPeriod' || outcome?.type === 'setFilters'}
	{#if turn.undone}
		<p class="text-muted-foreground">The dashboard is as it was before.</p>
	{:else}
		<p>
			{#if outcome.type === 'setFilters'}
				{describeChange(outcome.filters, table)}
			{:else if outcome.period}
				The dashboard now shows {describePeriod(outcome.period)}. Elements with dates of their own
				keep them.
			{:else}
				The dashboard now shows all dates.
			{/if}
		</p>
		{#if turn.undo}
			<Button variant="outline" size="xs" class="w-fit" onclick={() => turn.revert()}>
				<Undo2Icon data-icon="inline-start" /> Undo
			</Button>
		{/if}
	{/if}
{:else if outcome?.type === 'categorize'}
	<CategorizeRequest {table} />
{:else if outcome?.type === 'unknown'}
	{const { column, value, suggestions } = $derived(outcome)}
	<p>
		“{value}” is not in {column}.{suggestions.length > 0 ? ' Did you mean one of these?' : ''}
	</p>
	{#if suggestions.length > 0}
		<div class="flex flex-wrap gap-1.5">
			{#each suggestions as suggestion (suggestion)}
				<Button
					variant="outline"
					size="xs"
					onclick={() => onask(withName(turn.text, value, suggestion))}
				>
					{suggestion}
				</Button>
			{/each}
		</div>
	{/if}
{:else if outcome?.type === 'text'}
	<p>{outcome.text}</p>
	<p class="text-muted-foreground">Written by the AI without looking at the data.</p>
{/if}
