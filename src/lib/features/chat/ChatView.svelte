<script lang="ts">
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';
	import MessageCircleQuestionMarkIcon from '@lucide/svelte/icons/message-circle-question-mark';
	import SquareIcon from '@lucide/svelte/icons/square';
	import type { Attachment } from 'svelte/attachments';
	import type { Table } from '#lib/api/index.ts';
	import * as Bubble from '#lib/components/ui/bubble/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import * as InputGroup from '#lib/components/ui/input-group/index.ts';
	import * as Message from '#lib/components/ui/message/index.ts';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import ChatAnswer from './ChatAnswer.svelte';
	import ChatSteps from './ChatSteps.svelte';
	import type { ChatHost, Conversation } from './conversation.svelte.ts';
	import { exampleQuestions } from './describe.ts';

	interface Props {
		table: Table;
		conversation: Conversation;
		/** The dates that periods in questions are about. */
		dateColumn: string | null;
		host: ChatHost;
		/** Whether the user sees fewer rows elsewhere than the answers are about. */
		limited: boolean;
	}

	/** Answers questions about a table. */
	let { table, conversation, dateColumn, host, limited }: Props = $props();

	const ai = useAi();
	const catalog = useCatalog();
	const model = $derived(ai.status?.models.find(({ id }) => id === ai.status?.chosen));

	/** Good enough to sort rows, but questions are harder. */
	const isSmallest = $derived(model !== undefined && model === ai.status?.models[0]);

	const ask = (text: string) =>
		conversation.ask(text, { table: table.name, dateColumn }, catalog.version, ai, host);

	function submit(event: SubmitEvent) {
		event.preventDefault();
		void ask(conversation.draft);
	}

	/** Enter sends, as in other chats. It also confirms a word in some scripts, which must not send. */
	function sendOnEnter(event: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) {
		if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
		event.preventDefault();
		event.currentTarget.form?.requestSubmit();
	}

	let scroller = $state<HTMLElement>();

	/** Keeps the last question in view, with as much of its answer as fits. */
	const showLast: Attachment<HTMLElement> = (element) => {
		const observer = new ResizeObserver(() => {
			if (scroller) scroller.scrollTop = element.offsetTop;
		});
		observer.observe(element);
		if (scroller) observer.observe(scroller);
		return () => observer.disconnect();
	};
</script>

<div class="flex size-full min-h-0 flex-col gap-2">
	{#if conversation.turns.length > 0}
		<div
			bind:this={scroller}
			class="relative flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto pr-3"
			role="log"
			aria-label="Conversation"
			data-selectable
		>
			{#each conversation.turns as turn, index (turn.id)}
				<div
					class="flex shrink-0 flex-col gap-2"
					{@attach index === conversation.turns.length - 1 && showLast}
				>
					<Message.Root align="end">
						<Message.Content>
							<Bubble.Root variant="muted" align="end">
								<Bubble.Content class="whitespace-pre-wrap">{turn.text}</Bubble.Content>
							</Bubble.Root>
						</Message.Content>
					</Message.Root>
					<Message.Root>
						<Message.Content>
							{#if turn.steps.length > 0}<ChatSteps {turn} {table} />{/if}
							<ChatAnswer {turn} {table} onask={ask} />
						</Message.Content>
					</Message.Root>
				</div>
			{/each}
		</div>
	{:else}
		<Empty.Root class="min-h-0 flex-1 overflow-y-auto p-2">
			<Empty.Header>
				<Empty.Media variant="icon"><MessageCircleQuestionMarkIcon /></Empty.Media>
				<Empty.Title>Ask about “{table.name}”</Empty.Title>
				<Empty.Description>
					{#if ai.status && !ai.isInstalled}
						This needs an AI model, which is downloaded once and then runs on this computer.
					{:else}
						Ask about its data, or have the dates and filters of this dashboard changed. Everything
						stays on this computer.
						{#if isSmallest}
							{model?.name} often misunderstands questions, so check which rows an answer is about, or
							choose a larger model.
						{/if}
					{/if}
				</Empty.Description>
			</Empty.Header>
			<Empty.Content>
				{#if ai.status && !ai.isInstalled}
					<Button size="sm" onclick={() => (ai.configuring = true)}>Choose a model</Button>
				{:else}
					<div class="flex flex-wrap justify-center gap-1.5">
						{#each exampleQuestions(table) as question (question)}
							<Button
								variant="outline"
								size="sm"
								class="h-auto max-w-full py-1 whitespace-normal"
								disabled={ai.busy}
								onclick={() => ask(question)}
							>
								{question}
							</Button>
						{/each}
					</div>
				{/if}
			</Empty.Content>
		</Empty.Root>
	{/if}

	<form class="shrink-0" onsubmit={submit}>
		<InputGroup.Root>
			<InputGroup.Textarea
				class="max-h-24 min-h-9"
				rows={1}
				maxlength={1000}
				placeholder="Ask a question…"
				aria-label="Question about {table.name}"
				bind:value={conversation.draft}
				onkeydown={sendOnEnter}
			/>
			<InputGroup.Addon align="block-end">
				{#if model}
					<InputGroup.Button title="Choose another model" onclick={() => (ai.configuring = true)}>
						{model.name}
					</InputGroup.Button>
				{/if}
				{#if conversation.turns.length > 0 && !conversation.running}
					<InputGroup.Button onclick={() => conversation.clear()}>New chat</InputGroup.Button>
				{/if}
				{#if conversation.running}
					<InputGroup.Button
						class="ml-auto"
						variant="outline"
						size="icon-xs"
						aria-label="Stop"
						disabled={ai.stopping}
						onclick={() => ai.stop()}
					>
						<SquareIcon />
					</InputGroup.Button>
				{:else}
					<InputGroup.Button
						class="ml-auto"
						type="submit"
						variant="default"
						size="icon-xs"
						aria-label="Ask"
						disabled={conversation.draft.trim() === ''}
					>
						<ArrowUpIcon />
					</InputGroup.Button>
				{/if}
			</InputGroup.Addon>
		</InputGroup.Root>
	</form>
	{#if limited}
		<p class="shrink-0 text-xs text-muted-foreground">
			Answers include rows that the dashboard hides.
		</p>
	{/if}
</div>
