import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
	plugins: [
		tailwindcss(),
		sveltekit({
			// Tauri has no Node server, so the app is a static SPA with a fallback page.
			adapter: adapter({ fallback: 'index.html' }),
			compilerOptions: { runes: true }
		})
	],
	clearScreen: false,
	server: {
		// Tauri expects a fixed port (see `devUrl` in tauri.conf.json).
		port: 1420,
		strictPort: true,
		host: host || false,
		hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
		watch: { ignored: ['**/src-tauri/**'] }
	},
	test: {
		include: ['src/**/*.test.ts']
	}
});
