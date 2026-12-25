<script lang="ts">
	import SparklesIcon from '@lucide/svelte/icons/sparkles';
	import SquareIcon from '@lucide/svelte/icons/square';
	import { onDestroy } from 'svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { Textarea } from '#lib/components/ui/textarea/index.ts';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import type { FormulaDraft } from './formula-draft.svelte.ts';

	interface Props {
		draft: FormulaDraft;
		/** Shows how a description can look. */
		example: string;
		/** Called with the formula that the AI has written. */
		onwritten: (formula: string) => void;
	}

	/** Lets the user describe a formula in words, which the AI model turns into DAX. */
	let { draft, example, onwritten }: Props = $props();

	const id = $props.id();
	const ai = useAi();
	let wish = $state('');
	let writing = $state(false);
	/** The formula that the AI wrote last. */
	let written = $state<string | null>(null);
	onDestroy(() => writing && void ai.stop());

	async function write() {
		if (writing || wish.trim() === '') return;
		writing = true;
		const formula = await ai.help(() => draft.suggest(wish));
		writing = false;
		if (formula === null) return;
		written = formula;
		onwritten(formula);
	}

	/** Enter asks the AI. A new line needs Shift, as in a chat. */
	function onkeydown(event: KeyboardEvent) {
		if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
		event.preventDefault();
		void write();
	}
</script>

<Field.Field>
	<Field.Label for="{id}-wish">Describe it in words</Field.Label>
	<div class="flex items-start gap-2">
		<Textarea
			id="{id}-wish"
			class="min-h-9 flex-1"
			rows={1}
			bind:value={wish}
			maxlength={1000}
			readonly={writing}
			placeholder={example}
			aria-describedby="{id}-help"
			{onkeydown}
		/>
		{#if writing}
			<Button variant="outline" disabled={ai.stopping} onclick={() => ai.stop()}>
				<SquareIcon data-icon="inline-start" /> Stop
			</Button>
		{:else}
			<Button variant="outline" disabled={ai.busy || wish.trim() === ''} onclick={write}>
				<SparklesIcon data-icon="inline-start" /> Write formula
			</Button>
		{/if}
	</div>
	<Field.Description id="{id}-help" class="flex items-center gap-1.5" aria-live="polite">
		{#if writing}
			<Spinner class="size-3" /> The AI is writing the formula. This can take a minute.
		{:else if written !== null && written === draft.formula}
			The AI wrote this formula. It can make mistakes, so check the first rows below.
		{:else if ai.busy}
			The AI model is busy with something else.
		{:else if ai.status?.isInstalled}
			The AI model on this computer turns this into a formula, or changes the one below.
		{:else}
			The AI model turns this into a formula. It has to be downloaded once.
		{/if}
	</Field.Description>
</Field.Field>
