<script lang="ts">
	import BrainIcon from '@lucide/svelte/icons/brain';
	import CircleQuestionMarkIcon from '@lucide/svelte/icons/circle-question-mark';
	import DatabaseIcon from '@lucide/svelte/icons/database';
	import RouteIcon from '@lucide/svelte/icons/route';
	import Table2Icon from '@lucide/svelte/icons/table-2';
	import type { ChatStep, Table } from '#lib/api/index.ts';
	import * as Trace from '#lib/components/ui/trace/index.ts';
	import type { Turn } from './conversation.svelte.ts';
	import { describeRows, formatDuration, stepLabels } from './describe.ts';

	interface Props {
		turn: Turn;
		table: Table;
	}

	/** Shows what is being done for an answer, and later how it came about. */
	let { turn, table }: Props = $props();

	const icons: Record<ChatStep, typeof BrainIcon> = {
		readTable: Table2Icon,
		prepareModel: BrainIcon,
		understand: CircleQuestionMarkIcon,
		query: DatabaseIcon
	};

	const outcome = $derived(turn.reply?.outcome);
	const source = $derived(
		outcome?.type === 'values' || outcome?.type === 'rows' ? outcome.source : null
	);
	const total = $derived(turn.steps.reduce((sum, step) => sum + (step.milliseconds ?? 0), 0));
	const failed = $derived(turn.error !== null);
</script>

{#snippet steps()}
	<Trace.Root>
		{#each turn.steps as { name, milliseconds } (name)}
			{const Icon = $derived(icons[name])}
			{const isOver = $derived(milliseconds !== null)}
			{const broke = $derived(!turn.running && !turn.reply && name === turn.steps.at(-1)?.name)}
			<Trace.Line status={isOver ? (broke && failed ? 'error' : undefined) : 'running'}>
				<Trace.Icon><Icon /></Trace.Icon>
				<Trace.Title>
					{isOver && !broke ? stepLabels[name].done : stepLabels[name].running}
				</Trace.Title>
				{#if milliseconds !== null}
					<Trace.Description class="tabular-nums">{formatDuration(milliseconds)}</Trace.Description>
				{:else if name === 'prepareModel'}
					<Trace.Description>takes longest the first time</Trace.Description>
				{/if}
			</Trace.Line>
		{/each}
	</Trace.Root>
{/snippet}

{#if turn.running}
	{@render steps()}
{:else}
	<Trace.Collapsible>
		<Trace.CollapsibleTrigger>
			<Trace.Line status={failed ? 'error' : undefined}>
				<Trace.Icon><RouteIcon /></Trace.Icon>
				<Trace.Title>
					{turn.reply ? 'Answered' : failed ? 'Failed' : 'Stopped'} after {formatDuration(total)}
				</Trace.Title>
			</Trace.Line>
		</Trace.CollapsibleTrigger>
		<Trace.CollapsibleContent class="flex flex-col gap-2">
			{@render steps()}
			{#if turn.reply && turn.reply.question !== turn.text}
				<p>Understood as “{turn.reply.question}”</p>
			{/if}
			{#if source}
				<p>
					Rows that count: {describeRows(source.filters, table.columns)}. The query itself took
					{formatDuration(source.milliseconds)}.
				</p>
				<pre
					class="max-h-48 overflow-auto rounded-md bg-muted p-2 font-mono text-xs whitespace-pre-wrap">{source.sql}</pre>
			{/if}
		</Trace.CollapsibleContent>
	</Trace.Collapsible>
{/if}
