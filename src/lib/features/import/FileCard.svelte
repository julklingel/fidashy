<script lang="ts">
	import KeyRoundIcon from '@lucide/svelte/icons/key-round';
	import XIcon from '@lucide/svelte/icons/x';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import * as Tabs from '#lib/components/ui/tabs/index.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import ColumnTypeIcon from '#lib/features/catalog/ColumnTypeIcon.svelte';
	import { count, formatBytes, formatNumber, formatPercent } from '#lib/format.ts';
	import DatasetPreview from './DatasetPreview.svelte';
	import { useImportSession, type ImportFile } from './session.svelte.ts';

	let { file }: { file: ImportFile } = $props();

	const session = useImportSession();
	const delimiters: Record<string, string> = {
		',': 'comma',
		';': 'semicolon',
		'\t': 'tab',
		'|': 'pipe'
	};
	const result = $derived(file.result);
</script>

<article class="overflow-hidden rounded-lg border bg-card">
	<header class="flex items-center gap-3 py-2.5 pr-2 pl-3">
		<div class="min-w-0 flex-1">
			<h2 class="truncate font-medium" title={file.path}>{file.name}</h2>
			<p class="text-xs text-muted-foreground tabular-nums">
				{#if result && file.status === 'ready'}
					{count(result.rowCount, 'row')}, {count(result.columns.length, 'column')},
					{formatBytes(result.sizeBytes)}, separated by {delimiters[result.delimiter]}
				{:else if file.status === 'reading'}
					Reading every row to find the column types…
				{:else if file.status === 'waiting'}
					Waiting
				{:else}
					<span class="text-destructive">{file.error}</span>
				{/if}
			</p>
		</div>
		{#if file.status === 'reading'}
			<Spinner class="text-muted-foreground" />
		{/if}
		<Button
			variant="ghost"
			size="icon-sm"
			aria-label="Remove {file.name}"
			onclick={() => session.remove(file)}
		>
			<XIcon />
		</Button>
	</header>

	{#if result && file.status === 'ready'}
		<Tabs.Root value="columns" class="gap-0 border-t">
			<div class="flex items-center justify-between gap-4 px-3 py-2">
				<Tabs.List>
					<Tabs.Trigger value="columns">Columns</Tabs.Trigger>
					<Tabs.Trigger value="rows">First rows</Tabs.Trigger>
				</Tabs.List>
				<label class="flex items-center gap-2 text-xs">
					<Checkbox
						bind:checked={
							() => result.hasHeader, (checked) => void session.setHeader(file, checked)
						}
					/>
					First row has the column names
				</label>
			</div>
			<Tabs.Content value="columns" class="max-h-72 overflow-y-auto">
				<table class="w-full text-xs">
					<thead class="sticky top-0 bg-card text-muted-foreground">
						<tr class="border-b text-left">
							<th class="px-3 py-1.5 font-normal">Name</th>
							<th class="px-3 py-1.5 font-normal">Type</th>
							<th class="px-3 py-1.5 text-right font-normal">Empty</th>
							<th class="px-3 py-1.5 text-right font-normal">Different values</th>
						</tr>
					</thead>
					<tbody>
						{#each result.columns as column (column.name)}
							<tr class="border-b last:border-0">
								<td class="px-3 py-1.5" data-selectable>
									<span class="flex items-center gap-1.5 font-medium">
										{column.name}
										{#if column.likelyKey}
											<KeyRoundIcon
												class="size-3.5 text-primary"
												aria-label="Probably identifies each row"
											/>
										{/if}
									</span>
								</td>
								<td class="px-3 py-1.5">
									<span class="flex items-center gap-1.5">
										<ColumnTypeIcon type={column.type} />
										{columnTypes[column.type].label}
									</span>
								</td>
								<td class="px-3 py-1.5 text-right tabular-nums">
									{formatPercent(column.emptyCount, result.rowCount)}
								</td>
								<td class="px-3 py-1.5 text-right tabular-nums">
									{column.distinctCount > 1000 ? 'about ' : ''}{formatNumber(column.distinctCount)}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</Tabs.Content>
			<Tabs.Content value="rows">
				<DatasetPreview dataset={result} />
			</Tabs.Content>
		</Tabs.Root>
	{/if}
</article>
