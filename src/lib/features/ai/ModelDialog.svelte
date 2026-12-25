<script lang="ts">
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import { formatBytes, formatPercent } from '#lib/format.ts';
	import { useAi } from './ai.svelte.ts';
	import { formatMemory } from './describe.ts';

	/** Downloads and removes the AI model. Mount it while `ai.configuring` is set. */
	const ai = useAi();
	const { status, download } = $derived(ai);

	const close = () => (ai.configuring = false);
</script>

<Dialog.Root bind:open={ai.configuring}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>AI model</Dialog.Title>
			<Dialog.Description>
				It suggests categories, sorts rows, writes formulas from your description, and finds columns
				that belong together. It runs on this computer, and your data never leaves it.
			</Dialog.Description>
		</Dialog.Header>
		{#if status}
			<dl class="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1.5 text-sm">
				<dt class="text-muted-foreground">Model</dt>
				<dd>{status.name}</dd>
				<dt class="text-muted-foreground">Download</dt>
				<dd>{formatBytes(status.size)}, once, from huggingface.co</dd>
				<dt class="text-muted-foreground">Memory</dt>
				<dd>
					{formatMemory(status.neededMemory)} while it runs. This computer has {formatMemory(
						status.memory
					)}.
				</dd>
			</dl>
			{#if !status.hasEnoughMemory}
				<Alert.Root variant="destructive">
					<Alert.Title>This computer may be too small for it</Alert.Title>
					<Alert.Description>
						A run could be very slow, stop early, or slow down other apps. Everything else works
						without the model: Fidashy still remembers your own decisions.
					</Alert.Description>
				</Alert.Root>
			{/if}
			{#if download}
				<div class="grid gap-2" role="status">
					<Progress value={download.done} max={download.total} aria-label="Download" />
					<p class="text-xs text-muted-foreground tabular-nums">
						{formatBytes(download.done)} of {formatBytes(download.total)},
						{formatPercent(download.done, download.total)}
					</p>
				</div>
			{/if}
		{/if}
		<Dialog.Footer>
			{#if download}
				<Button variant="outline" disabled={ai.stopping} onclick={() => ai.stop()}>
					Stop download
				</Button>
				<Button onclick={close}>Continue in the background</Button>
			{:else if status?.isInstalled}
				<Button variant="outline" disabled={ai.busy} onclick={() => ai.removeModel()}>
					Remove model
				</Button>
				<Button onclick={close}>Done</Button>
			{:else}
				<Button variant="outline" onclick={close}>Not now</Button>
				<Button disabled={!status || ai.busy} onclick={() => ai.fetchModel()}>
					{status?.downloaded ? 'Continue download' : 'Download'}
				</Button>
			{/if}
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
