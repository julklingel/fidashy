<script lang="ts">
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import CombineStep from '#lib/features/import/CombineStep.svelte';
	import FilesStep from '#lib/features/import/FilesStep.svelte';
	import OutputCard from '#lib/features/import/OutputCard.svelte';
	import { useImportSession } from '#lib/features/import/session.svelte.ts';
	import { count } from '#lib/format.ts';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';

	const session = useImportSession();

	const titles = { files: 'Import CSV', combine: 'Combine files', save: 'Save data' };
	const combination = $derived(session.combination);
	const canSave = $derived(session.outputs.every((output) => output.saved || output.complete));

	async function combine() {
		try {
			await session.combine();
		} catch {
			// The combination shows its own error.
		}
	}

	async function finish() {
		const outputs = await session.finish();
		if (!outputs) return;
		const tables = outputs.map((output) => output.target);
		const total = (key: 'rowsAdded' | 'rowsSkipped') =>
			outputs.reduce((sum, output) => sum + (output.outcome?.[key] ?? 0), 0);
		const skipped = total('rowsSkipped');
		const description =
			skipped > 0
				? `${count(total('rowsAdded'), 'row')} added, ${count(skipped, 'duplicate')} skipped`
				: undefined;
		const [table] = tables;
		if (table && new Set(tables).size === 1) {
			toast.success(`Saved to “${table}”`, { description });
			await goto(`${resolve('/table')}?name=${encodeURIComponent(table)}`);
		} else {
			toast.success(`Saved to ${tables.length} tables`, { description });
			await goto(resolve('/'));
		}
	}
</script>

<PageHeader title={titles[session.step]} />

<div class="min-h-0 flex-1 overflow-y-auto">
	<div class={['mx-auto max-w-4xl p-4', session.files.length === 0 && 'h-full']}>
		{#if session.step === 'files'}
			<FilesStep />
		{:else if session.step === 'combine' && combination}
			<CombineStep {combination} />
		{:else}
			<div class="grid gap-3">
				{#each session.outputs as output (output.dataset.id)}
					<OutputCard {output} />
				{/each}
			</div>
		{/if}
	</div>
</div>

{#if session.files.length > 0}
	<footer class="flex shrink-0 items-center gap-2 border-t px-4 py-3">
		{#if session.step === 'files'}
			<Button variant="ghost" onclick={() => session.reset()}>Cancel import</Button>
			<Button
				class="ml-auto"
				disabled={session.reading || session.ready.length === 0}
				onclick={() => session.proceed()}
			>
				Continue
			</Button>
		{:else if session.step === 'combine'}
			<Button variant="ghost" disabled={session.locked} onclick={() => session.back()}>Back</Button>
			<Button class="ml-auto" disabled={!combination?.complete || session.locked} onclick={combine}>
				{#if session.locked}<Spinner data-icon="inline-start" />{/if}
				{combination?.strategy === 'separate' ? 'Continue' : 'Combine files'}
			</Button>
		{:else}
			{#if session.partlySaved}
				<!-- Going back would offer the finished ones again. -->
				<Button variant="ghost" disabled={session.locked} onclick={() => session.reset()}>
					Discard the rest
				</Button>
			{:else}
				<Button variant="ghost" disabled={session.locked} onclick={() => session.back()}>
					Back
				</Button>
			{/if}
			<Button class="ml-auto" disabled={session.locked || !canSave} onclick={finish}>
				{#if session.locked}<Spinner data-icon="inline-start" />{/if}
				{session.outputs.length > 1 ? 'Save all' : 'Save'}
			</Button>
		{/if}
	</footer>
{/if}
