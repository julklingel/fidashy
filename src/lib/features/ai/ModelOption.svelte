<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import TrashIcon from '@lucide/svelte/icons/trash-2';
	import type { ModelStatus } from '#lib/api/index.ts';
	import { Badge } from '#lib/components/ui/badge/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Progress } from '#lib/components/ui/progress/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import { formatBytes, formatPercent } from '#lib/format.ts';
	import { useAi } from './ai.svelte.ts';
	import { describeFit, formatMemory } from './describe.ts';

	interface Props {
		model: ModelStatus;
		ondelete: () => void;
	}

	/** A model in the list of the dialog. Only an installed one can be picked. */
	let { model, ondelete }: Props = $props();

	const id = $props.id();
	const ai = useAi();
	const download = $derived(ai.download?.id === model.id ? ai.download : null);
	const isRecommended = $derived(ai.status?.recommended === model.id);
	const warning = $derived(describeFit(model));
</script>

<div class="flex flex-col gap-3 rounded-lg p-3 ring-1 ring-foreground/10">
	<Field.Field orientation="horizontal" data-disabled={!model.isInstalled}>
		<RadioGroup.Item
			{id}
			value={model.id}
			disabled={!model.isInstalled}
			aria-describedby="{id}-about"
		/>
		<Field.Content>
			<!-- The name stays readable, because the model can still be downloaded. -->
			<Field.Label for={id} class="opacity-100!">
				{model.name}
				{#if isRecommended}<Badge variant="secondary">Recommended</Badge>{/if}
			</Field.Label>
			<Field.Description id="{id}-about">
				{model.description}
				{formatBytes(model.size)} download, {formatMemory(model.neededMemory)} of memory while it runs.
				{#if warning}<span class="text-destructive">{warning}</span>{/if}
			</Field.Description>
		</Field.Content>
		{#if download}
			<Button variant="outline" size="sm" disabled={ai.stopping} onclick={() => ai.stop()}>
				Stop
			</Button>
		{:else}
			{#if !model.isInstalled}
				<Button
					variant={isRecommended && !ai.isInstalled ? 'default' : 'outline'}
					size="sm"
					disabled={ai.busy}
					aria-label="{model.downloaded ? 'Continue' : 'Download'} {model.name}"
					onclick={() => ai.fetchModel(model)}
				>
					<DownloadIcon data-icon="inline-start" />
					{model.downloaded ? 'Continue' : 'Download'}
				</Button>
			{/if}
			{#if model.isInstalled || model.downloaded}
				<Button
					variant="ghost"
					size="icon-sm"
					disabled={ai.busy}
					aria-label="Delete {model.name}"
					onclick={ondelete}
				>
					<TrashIcon />
				</Button>
			{/if}
		{/if}
	</Field.Field>
	{#if download}
		<div class="flex flex-col gap-2" role="status">
			<Progress value={download.done} max={download.total} aria-label="Download" />
			<p class="text-xs text-muted-foreground tabular-nums">
				{formatBytes(download.done)} of {formatBytes(download.total)},
				{formatPercent(download.done, download.total)}
			</p>
		</div>
	{/if}
</div>
