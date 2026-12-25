<script lang="ts">
	import type { Format } from '#lib/api/index.ts';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import RadioOption from '#lib/components/RadioOption.svelte';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import { count, formatNumber } from '#lib/format.ts';
	import { readable, type ColumnActions } from './column-actions.svelte.ts';

	let { actions }: { actions: ColumnActions } = $props();

	const change = $derived(actions.changing);
	const formats = $derived(change ? readable(change.check) : []);
	const outcome = $derived(change?.check.outcomes.find((o) => o.format === actions.format));
	const possible = $derived(formats.length > 0);

	const examples: Record<Format, string> = {
		standard: 'Year-month-day, such as 2024-12-31',
		decimalComma: 'Decimal comma, such as 1.234,56',
		dayMonthDots: 'Day.month.year, such as 31.12.2024',
		dayMonthSlashes: 'Day/month/year, such as 31/12/2024',
		monthDaySlashes: 'Month/day/year, such as 12/31/2024'
	};
	const example = (format: Format) =>
		format === 'standard' && change?.type === 'decimal'
			? 'Decimal point, such as 1234.56'
			: examples[format];
</script>

<AlertDialog.Root
	bind:open={() => change !== null, (open) => !open && !actions.busy && (actions.changing = null)}
>
	<AlertDialog.Content>
		{#if change && outcome}
			<AlertDialog.Header>
				<AlertDialog.Title>
					Change “{change.column}” to {columnTypes[change.type].label.toLowerCase()}?
				</AlertDialog.Title>
				<AlertDialog.Description>
					{#if !possible}
						None of the {count(change.check.values, 'value')} can be converted, such as “{outcome.lostExample}”.
					{:else if change.table.linked}
						The source tables keep their values.
					{:else}
						This cannot be undone.
					{/if}
				</AlertDialog.Description>
			</AlertDialog.Header>
			{#if formats.length > 1}
				<Field.Set>
					<Field.Legend variant="label">How are the values written?</Field.Legend>
					<RadioGroup.Root bind:value={actions.format}>
						{#each formats as { format } (format)}
							<RadioOption value={format}>{example(format)}</RadioOption>
						{/each}
					</RadioGroup.Root>
				</Field.Set>
			{/if}
			{#if possible}
				<ul class="grid gap-1 text-xs text-warning">
					{#if outcome.lost > 0}
						<li>
							{formatNumber(outcome.lost)} of {count(change.check.values, 'value')} cannot be converted
							and will be empty, such as “{outcome.lostExample}”.
						</li>
					{/if}
					{#if outcome.changed > 0}
						<li>
							{count(outcome.changed, 'value')} will not stay exactly the same, such as “{outcome.changedExample}”.
						</li>
					{/if}
					{#if outcome.shortYears > 0}
						<li>
							{count(outcome.shortYears, 'date')} with a two-digit year: 00 to 68 become 2000 to 2068,
							and 69 to 99 become 1969 to 1999.
						</li>
					{/if}
				</ul>
			{/if}
		{/if}
		<AlertDialog.Footer>
			<AlertDialog.Cancel disabled={actions.busy}>Cancel</AlertDialog.Cancel>
			<AlertDialog.Action
				disabled={!possible || actions.busy}
				onclick={() => actions.confirmChange()}
			>
				Change type
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
