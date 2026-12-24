import { createContext } from 'svelte';
import { analysis, messageOf, type Analysis, type Dataset } from '#lib/api/index.ts';
import type { Catalog } from '#lib/features/catalog/catalog.svelte.ts';
import { Combination } from './combination.svelte.ts';
import { Output } from './output.svelte.ts';

const PARALLEL_READS = 2;

export type Step = 'files' | 'combine' | 'save';

/** A file the user added, and what is known about it so far. */
export class ImportFile {
	readonly name: string;
	status = $state<'waiting' | 'reading' | 'ready' | 'failed'>('waiting');
	result = $state.raw<Analysis | null>(null);
	error = $state<string | null>(null);

	constructor(readonly path: string) {
		this.name = path.split(/[\\/]/).pop() ?? path;
	}
}

/**
 * One import from dropped files to saved tables. It lives as long as the window, so looking at a
 * table in between does not lose it.
 */
export class ImportSession {
	files = $state<ImportFile[]>([]);
	step = $state<Step>('files');
	dropping = $state(false);
	combination = $state.raw<Combination | null>(null);
	outputs = $state.raw<Output[]>([]);

	readonly ready = $derived(
		this.files.flatMap((file) => (file.status === 'ready' && file.result ? [file.result] : []))
	);
	readonly reading = $derived(
		this.files.some((file) => file.status === 'waiting' || file.status === 'reading')
	);

	/** While data is being combined or saved, the files must not change. */
	readonly locked = $derived(
		this.combination?.running === true || this.outputs.some((output) => output.saving)
	);
	readonly partlySaved = $derived(this.outputs.some((output) => output.saved));

	#merged: Dataset | null = null;
	#active = 0;

	constructor(readonly catalog: Catalog) {}

	add(paths: string[]) {
		const known = new Set(this.files.map((file) => file.path));
		const added = [...new Set(paths)].filter((path) => !known.has(path));
		if (added.length === 0) return;
		this.#backToFiles();
		this.files.push(...added.map((path) => new ImportFile(path)));
		this.#readNext();
	}

	remove(file: ImportFile) {
		this.#backToFiles();
		this.files = this.files.filter((other) => other !== file);
		if (file.result) void analysis.discard([file.result.id]);
	}

	/** Reads the file again with or without treating its first row as column names. */
	setHeader(file: ImportFile, hasHeader: boolean) {
		this.#backToFiles();
		return this.#read(file, hasHeader);
	}

	/** Leaves the file list: straight to saving for a single file, otherwise to combining. */
	async proceed() {
		if (this.ready.length === 1) {
			this.#save(this.ready);
			return;
		}
		this.combination ??= new Combination(this.ready);
		this.step = 'combine';
		await this.combination.load();
	}

	/** Runs the chosen merge and moves on to saving. */
	async combine() {
		if (!this.combination) return;
		this.#dropMerged();
		const merged = await this.combination.run();
		this.#merged = merged;
		this.#save(merged ? [merged] : this.ready);
	}

	back() {
		this.step = this.step === 'save' && this.combination ? 'combine' : 'files';
	}

	/** Saves everything that is not saved yet. Returns the tables if all of it worked. */
	async finish(): Promise<string[] | null> {
		for (const output of this.outputs) {
			if (!output.saved) await output.save();
		}
		await this.catalog.refresh();
		if (!this.outputs.every((output) => output.saved)) return null;
		const tables = this.outputs.map((output) => output.target);
		this.reset();
		return tables;
	}

	reset() {
		const ids = this.files.flatMap((file) => file.result?.id ?? []);
		if (ids.length > 0) void analysis.discard(ids);
		this.#backToFiles();
		this.files = [];
	}

	#save(datasets: Dataset[]) {
		const names = new Set<string>();
		this.outputs = datasets.map((dataset) => {
			let name = this.catalog.freeName(dataset.name);
			for (let suffix = 2; names.has(name.toLowerCase()); suffix += 1) {
				name = this.catalog.freeName(`${dataset.name}_${suffix}`);
			}
			names.add(name.toLowerCase());
			return new Output(dataset, name);
		});
		this.step = 'save';
		if (this.catalog.tables.length > 0) {
			for (const output of this.outputs) void output.load();
		}
	}

	#backToFiles() {
		this.step = 'files';
		this.combination = null;
		this.outputs = [];
		this.#dropMerged();
	}

	#dropMerged() {
		if (this.#merged) void analysis.discard([this.#merged.id]);
		this.#merged = null;
	}

	#readNext() {
		while (this.#active < PARALLEL_READS) {
			const next = this.files.find((file) => file.status === 'waiting');
			if (!next) return;
			this.#active += 1;
			void this.#read(next).finally(() => {
				this.#active -= 1;
				this.#readNext();
			});
		}
	}

	async #read(file: ImportFile, hasHeader?: boolean) {
		const previous = file.result;
		file.status = 'reading';
		file.error = null;
		try {
			const result = await analysis.analyzeFile(file.path, hasHeader);
			if (!this.files.includes(file)) {
				// Removed while it was being read.
				void analysis.discard([result.id]);
				return;
			}
			file.result = result;
			file.status = 'ready';
		} catch (error) {
			file.result = null;
			file.error = messageOf(error);
			file.status = 'failed';
		}
		if (previous) void analysis.discard([previous.id]);
	}
}

export const [useImportSession, provideImportSession] = createContext<ImportSession>();
