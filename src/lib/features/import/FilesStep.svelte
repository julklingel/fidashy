<script lang="ts">
	import { open } from '@tauri-apps/plugin-dialog';
	import FilePlus2Icon from '@lucide/svelte/icons/file-plus-2';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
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
	<Empty.Root class="h-full min-h-64 border-2">
		<Empty.Header>
			<Empty.Media variant="icon"><FilePlus2Icon /></Empty.Media>
			<Empty.Title>Drop one or more CSV files here</Empty.Title>
			<Empty.Description>Your files are only read, never changed or uploaded.</Empty.Description>
		</Empty.Header>
		<Empty.Content>
			<Button onclick={choose}>Choose files</Button>
		</Empty.Content>
	</Empty.Root>
{:else}
	<div class="grid gap-3">
		{#each session.files as file (file.path)}
			<FileCard {file} />
		{/each}
		<Button variant="outline" class="justify-self-start" onclick={choose}>
			<FilePlus2Icon data-icon="inline-start" /> Add files
		</Button>
	</div>
{/if}
