<script lang="ts">
	import type { ModelStatus } from '#lib/api/index.ts';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import { formatBytes } from '#lib/format.ts';
	import { useAi } from './ai.svelte.ts';
	import { describeComputer } from './describe.ts';
	import ModelOption from './ModelOption.svelte';

	/** Downloads, picks and deletes AI models. Mount it while `ai.configuring` is set. */
	const ai = useAi();

	let deleting = $state.raw<ModelStatus | null>(null);

	function remove() {
		if (deleting) void ai.removeModel(deleting.id);
		deleting = null;
	}
</script>

<Dialog.Root bind:open={ai.configuring}>
	<Dialog.Content class="max-h-[calc(100svh-2rem)] overflow-y-auto sm:max-w-xl">
		<Dialog.Header>
			<Dialog.Title>AI models</Dialog.Title>
			<Dialog.Description>
				A model answers questions on a dashboard, suggests categories, sorts rows, writes formulas
				from your description, and finds columns that belong together. It is downloaded once from
				huggingface.co and then runs on this computer. Your data never leaves it.
			</Dialog.Description>
		</Dialog.Header>
		{#if ai.status}
			<p class="text-xs/relaxed text-muted-foreground">{describeComputer(ai.status)}</p>
			{#if !ai.status.recommended}
				<Alert.Root variant="destructive">
					<Alert.Title>This computer may be too small for AI</Alert.Title>
					<Alert.Description>
						A run could be very slow, stop early, or slow down other apps. Everything else works
						without a model: Fidashy still remembers your own decisions.
					</Alert.Description>
				</Alert.Root>
			{/if}
			<RadioGroup.Root
				class="gap-2"
				aria-label="Model that does the work"
				bind:value={() => ai.status?.chosen ?? '', (id) => ai.chooseModel(id)}
			>
				{#each ai.status.models as model (model.id)}
					<ModelOption {model} ondelete={() => (deleting = model)} />
				{/each}
			</RadioGroup.Root>
		{/if}
		<Dialog.Footer>
			<Button variant="outline" onclick={() => (ai.configuring = false)}>
				{ai.download ? 'Continue in the background' : 'Done'}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root bind:open={() => deleting !== null, (open) => !open && (deleting = null)}>
	<AlertDialog.Content>
		{#if deleting}
			<AlertDialog.Header>
				<AlertDialog.Title>Delete {deleting.name}?</AlertDialog.Title>
				<AlertDialog.Description>
					This frees {formatBytes(deleting.isInstalled ? deleting.size : deleting.downloaded)}. To
					use the model again, you have to download it again. Your categories and formulas stay.
				</AlertDialog.Description>
			</AlertDialog.Header>
		{/if}
		<AlertDialog.Footer>
			<AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={remove}>Delete model</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
