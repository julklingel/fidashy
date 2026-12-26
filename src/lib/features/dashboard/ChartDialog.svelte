<script lang="ts">
	import MessageCircleQuestionMarkIcon from '@lucide/svelte/icons/message-circle-question-mark';
	import { messageOf, type ChartContent, type ChartSpec, type Filter } from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import ChartForm from '#lib/features/chart/ChartForm.svelte';
	import { exampleQuestions } from '#lib/features/chat/describe.ts';
	import ChartView from '#lib/features/chart/ChartView.svelte';
	import {
		describeSpec,
		normalizeSpec,
		problems,
		suggestSpec,
		withFilters
	} from '#lib/features/chart/spec.ts';

	interface Props {
		/** The chart to edit. A new one starts without. */
		content?: ChartContent;
		/** Filters of the dashboard for a chart. */
		limitsOf: (spec: ChartSpec) => Filter[];
		onsave: (content: ChartContent) => Promise<unknown>;
		onclose: () => void;
	}

	/** Creates or edits a chart, with a preview. Mount it to open it. */
	let { content, limitsOf, onsave, onclose }: Props = $props();

	const id = $props.id();
	const catalog = useCatalog();

	const blank: ChartSpec = {
		kind: 'bar',
		table: '',
		x: '',
		grain: null,
		aggregate: 'count',
		y: null,
		category: null,
		detail: null,
		detailGrain: null,
		categoryGrain: null,
		across: null,
		totals: false,
		filters: [],
		columns: [],
		summaries: []
	};
	const [first] = catalog.tables;

	// The dialog edits a copy, so cancelling changes nothing.
	// svelte-ignore state_referenced_locally
	let title = $state(content?.title ?? '');
	// svelte-ignore state_referenced_locally
	let spec = $state.raw(
		content
			? normalizeSpec(content.spec, catalog.get(content.spec.table))
			: // With a single table there is nothing to choose.
				first && catalog.tables.length === 1
				? suggestSpec(first, 'bar')
				: blank
	);
	let error = $state<string | null>(null);
	let saving = $state(false);

	const dashboardFilters = $derived(limitsOf(spec));
	const examples = $derived.by(() => {
		const table = catalog.get(spec.table);
		return table ? exampleQuestions(table) : [];
	});
	const isComplete = $derived(problems(spec, catalog.get(spec.table)).size === 0);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (!isComplete || saving) return;
		saving = true;
		try {
			await onsave({ title: title.trim(), spec });
			onclose();
		} catch (cause) {
			error = messageOf(cause);
		} finally {
			saving = false;
		}
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && onclose()}>
	<Dialog.Content class="max-h-[calc(100svh-2rem)] overflow-y-auto sm:max-w-4xl">
		<form class="contents" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>{content ? 'Edit element' : 'New element'}</Dialog.Title>
				<Dialog.Description>
					It stays connected to its table and changes along with it.
				</Dialog.Description>
			</Dialog.Header>
			<div class="grid gap-6 sm:grid-cols-[16rem_1fr]">
				<Field.Group>
					<ChartForm {spec} onchange={(next) => (spec = next)} />
					<Field.Field>
						<Field.Label for={id}>Title</Field.Label>
						<Input
							{id}
							bind:value={title}
							maxlength={120}
							autocomplete="off"
							placeholder={isComplete ? describeSpec(spec) : ''}
						/>
					</Field.Field>
				</Field.Group>
				<!-- The preview fills its frame but must not stretch it, because a table can have any height. -->
				<div
					class="relative h-80 min-w-0 rounded-lg bg-card ring-1 ring-foreground/10 *:absolute *:inset-3 sm:h-auto"
				>
					{#if isComplete && spec.kind === 'chat'}
						<Empty.Root>
							<Empty.Header>
								<Empty.Media variant="icon"><MessageCircleQuestionMarkIcon /></Empty.Media>
								<Empty.Title>Questions about “{spec.table}”</Empty.Title>
								<Empty.Description>For example:</Empty.Description>
							</Empty.Header>
							<Empty.Content>
								{#each examples as question (question)}<p>“{question}”</p>{/each}
							</Empty.Content>
						</Empty.Root>
					{:else if isComplete}
						<div class="flex flex-col gap-2">
							<div class="min-h-0 flex-1">
								<ChartView spec={withFilters(spec, dashboardFilters)} />
							</div>
							{#if dashboardFilters.length > 0}
								<p class="text-center text-xs text-muted-foreground">
									The dates and filters of the dashboard apply as well.
								</p>
							{/if}
						</div>
					{:else}
						<p class="grid place-items-center text-center text-muted-foreground">
							{spec.table ? 'Choose the columns to show.' : 'Choose a table to see a preview.'}
						</p>
					{/if}
				</div>
			</div>
			<Dialog.Footer class="items-center">
				{#if error}<Field.Error class="mr-auto">{error}</Field.Error>{/if}
				<Button variant="outline" onclick={onclose}>Cancel</Button>
				<Button type="submit" disabled={!isComplete || saving}>
					{content ? 'Save' : 'Add'}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
