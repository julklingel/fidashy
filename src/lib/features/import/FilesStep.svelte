<script lang="ts">
	import { open } from '@tauri-apps/plugin-dialog';
	import FilePlus2Icon from '@lucide/svelte/icons/file-plus-2';
	import { Button } from '#lib/components/ui/button/index.ts';
	import FileCard from './FileCard.svelte';
	import { useImportSession } from './session.svelte.ts';

	const session = useImportSession();

	async function choose() {
		const paths = await open({
			multiple: true,
			filters: [
				{ name: 'CSV files', extensions: ['csv', 'tsv', 'txt'] },
				{ name: 'All files', extensions: ['*'] }
			]
		});
		if (paths) session.add(paths);
	}
</script>

{#if session.files.length === 0}
	<div class="grid h-full min-h-64 place-items-center rounded-lg border-2 border-dashed">
		<div class="flex flex-col items-center gap-3 text-center">
			<FilePlus2Icon class="size-8 text-muted-foreground" strokeWidth={1.5} />
			<div>
				<p class="font-medium">Drop one or more CSV files here</p>
				<p class="text-xs text-muted-foreground">
					Your files are only read, never changed or uploaded.
				</p>
			</div>
			<Button onclick={choose}>Choose files</Button>
		</div>
	</div>
{:else}
	<div class="grid gap-3">
		{#each session.files as file (file.path)}
			<FileCard {file} />
		{/each}
		<Button variant="outline" class="justify-self-start" onclick={choose}>
			<FilePlus2Icon /> Add files
		</Button>
	</div>
{/if}
