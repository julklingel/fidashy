import { link, messageOf, type ColumnType, type Table } from '#lib/api/index.ts';
import type { Ai } from '#lib/features/ai/ai.svelte.ts';
import type { Catalog } from '#lib/features/catalog/catalog.svelte.ts';
import { commonType } from '#lib/features/catalog/column-type.ts';
import {
	addSource,
	assign,
	combine,
	emptyMapping,
	fromDefinition,
	problemOf,
	removeSource,
	toDefinition,
	withoutBlank,
	type Mapping
} from './mapping.ts';

/** A linked table that is being created or changed. */
export class LinkEditor {
	name = $state('');
	/** Names of the source tables, in the order of their rows. */
	sources = $state.raw<string[]>([]);
	mappings = $state.raw<Mapping[]>([]);
	/** Whether new source tables bring their columns along. */
	suggesting = $state(true);
	/** What the AI model has put together last, or `null` if it was not asked. */
	paired = $state.raw<{ name: string; other: string }[] | null>(null);
	saving = $state(false);
	error = $state<string | null>(null);

	readonly tables = $derived(this.sources.flatMap((name) => this.catalog.get(name) ?? []));
	readonly problem = $derived(
		problemOf(this.sources, this.mappings) ??
			(this.name.trim() === '' ? 'Enter a name for the linked table.' : null)
	);

	constructor(
		readonly catalog: Catalog,
		readonly existing?: Table
	) {
		this.name = existing?.name ?? catalog.freeName('linked_table');
		if (existing?.linked) {
			this.sources = existing.linked.sources;
			this.mappings = fromDefinition(existing.linked);
		}
	}

	toggleSource(table: Table) {
		this.paired = null;
		if (this.sources.includes(table.name)) {
			this.sources = this.sources.filter((name) => name !== table.name);
			this.mappings = removeSource(this.mappings, table.name);
		} else {
			this.sources = [...this.sources, table.name];
			if (this.suggesting) this.mappings = addSource(this.mappings, table);
		}
	}

	/** Starts over with one empty column, and leaves the rest to the user. */
	clear() {
		this.suggesting = false;
		this.paired = null;
		this.mappings = [emptyMapping()];
	}

	/** Adds all columns that are not used yet, and pairs the ones with the same name. */
	suggest() {
		this.suggesting = true;
		this.paired = null;
		this.mappings = this.tables.reduce(addSource, withoutBlank(this.mappings));
	}

	/** Lets the AI model pair columns with different names. The user can go on meanwhile. */
	async pair(ai: Ai) {
		const asked = this.mappings;
		const matches = await ai.help(() => link.suggest(toDefinition(this.sources, asked)));
		if (!matches) return;
		const paired = [];
		for (const { from, into } of matches) {
			const [taken, target] = [asked[from]!, asked[into]!];
			const combined = combine(this.mappings, taken.id, target.id);
			if (combined === this.mappings) continue;
			this.mappings = combined;
			paired.push({ name: taken.name, other: target.name });
		}
		this.paired = paired;
	}

	assign(mapping: Mapping, table: string, column: string) {
		this.mappings = assign(this.mappings, mapping.id, table, column);
	}

	rename(mapping: Mapping, name: string) {
		this.mappings = this.mappings.map((m) => (m.id === mapping.id ? { ...m, name } : m));
	}

	add() {
		this.mappings = [...this.mappings, emptyMapping()];
	}

	remove(mapping: Mapping) {
		this.mappings = this.mappings.filter(({ id }) => id !== mapping.id);
	}

	/** The type of the linked column, and whether text is only the way out for different types. */
	typeOf(mapping: Mapping): { type: ColumnType; mixed: boolean } | null {
		const types = this.tables.flatMap(
			({ name, columns }) =>
				columns.find((column) => column.name === mapping.sources[name])?.type ?? []
		);
		if (types.length === 0) return null;
		const common = types.reduce(commonType);
		return {
			type: mapping.type ?? common,
			mixed: !mapping.type && common === 'text' && types.some((type) => type !== 'text')
		};
	}

	/** Returns whether it worked. */
	async save(): Promise<boolean> {
		this.saving = true;
		this.error = null;
		const definition = toDefinition(this.sources, this.mappings);
		try {
			if (this.existing) await link.update(this.existing.name, definition);
			else this.name = await link.create(this.name, definition);
			await this.catalog.refresh();
			return true;
		} catch (error) {
			this.error = messageOf(error);
			return false;
		} finally {
			this.saving = false;
		}
	}
}
